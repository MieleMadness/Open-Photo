//! Workspace-owned projects. Portable documents contain edit decisions, never access grants.
//! Per-asset root bindings are local metadata and can only be changed by verified import/relink.
use crate::{
    user_data, video_engine, video_probe, video_project,
    video_sequence::{self, Sequence},
};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

type Bindings = BTreeMap<String, String>;
#[path = "workspace_transitions.rs"]
pub(crate) mod transitions;
#[path = "workspace_waveform.rs"]
pub(crate) mod waveforms;
#[cfg(test)]
include!("phase_j_workspace_admission.rs");
struct Record {
    project: Sequence,
    revision: u64,
    bindings: Bindings,
}
#[derive(Serialize)]
pub struct Source {
    asset_id: String,
    path: Option<String>,
    root: Option<String>,
    status: String,
}
#[derive(Serialize)]
pub struct Loaded {
    project: Sequence,
    revision: u64,
    sources: Vec<Source>,
    transition_proposal: bool,
}
#[derive(Serialize)]
pub struct PreviousSave {
    id: i64,
    revision: Option<u64>,
    saved_at: Option<i64>,
    title: String,
    clips: usize,
    duration_seconds: f64,
}
#[derive(Serialize)]
pub struct ProjectList {
    projects: Vec<video_project::RecentProject>,
    warnings: Vec<String>,
}

// Keep the SQL identical for index construction and lookup. Invalid documents
// remain available for recovery without blocking unrelated source opens.
// Versions 2 and 3 share the assets array. Version 1 used a single asset.
const SINGLE_SOURCE_HASH: &str = "CASE WHEN json_valid(data) THEN
    CASE WHEN json_extract(data,'$.schema_version')=1 THEN json_extract(data,'$.asset.sha256')
         WHEN json_array_length(data,'$.assets')=1 THEN json_extract(data,'$.assets[0].sha256')
    END END";

fn initialize(db: &Connection) -> Result<(), String> {
    video_sequence::initialize(db)?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS workspace_video_projects(workspace TEXT NOT NULL,id TEXT NOT NULL,title TEXT NOT NULL,revision INTEGER NOT NULL,data TEXT NOT NULL,bindings TEXT NOT NULL,updated INTEGER NOT NULL,PRIMARY KEY(workspace,id));
      CREATE TABLE IF NOT EXISTS workspace_video_migrations(workspace TEXT NOT NULL,kind TEXT NOT NULL,legacy_id TEXT NOT NULL,project_id TEXT NOT NULL,PRIMARY KEY(workspace,kind,legacy_id));
      CREATE TABLE IF NOT EXISTS workspace_video_history(id INTEGER PRIMARY KEY,workspace TEXT NOT NULL,project_id TEXT NOT NULL,revision INTEGER,data TEXT NOT NULL,bindings TEXT NOT NULL,saved_at INTEGER);
      CREATE TRIGGER IF NOT EXISTS workspace_video_backup BEFORE UPDATE ON workspace_video_projects BEGIN
        INSERT INTO workspace_video_history(workspace,project_id,revision,data,bindings,saved_at) VALUES(old.workspace,old.id,old.revision,old.data,old.bindings,old.updated);
        DELETE FROM workspace_video_history WHERE workspace=old.workspace AND project_id=old.id AND id NOT IN (SELECT id FROM workspace_video_history WHERE workspace=old.workspace AND project_id=old.id ORDER BY id DESC LIMIT 20);
      END;").map_err(|e| e.to_string())?;
    db.execute_batch(&format!(
        "CREATE INDEX IF NOT EXISTS workspace_video_single_source
         ON workspace_video_projects(workspace, {SINGLE_SOURCE_HASH}, updated)"
    ))
    .map_err(|e| e.to_string())
}
fn database() -> Result<Connection, String> {
    let db = video_project::database()?;
    initialize(&db)?;
    Ok(db)
}
fn read(db: &Connection, workspace: &str, id: &str) -> Result<Record, String> {
    let row: Option<(String,u64,String)> = db.query_row("SELECT data,revision,bindings FROM workspace_video_projects WHERE workspace=?1 AND id=?2", params![workspace,id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(|e|e.to_string())?;
    let (data, revision, bindings) = row.ok_or("Project not found in this workspace")?;
    Ok(Record {
        project: video_sequence::parse(data.as_bytes())?,
        revision,
        bindings: serde_json::from_str(&bindings).map_err(|_| "Invalid local source references")?,
    })
}
fn store(
    db: &Connection,
    workspace: &str,
    project: &Sequence,
    bindings: &Bindings,
    expected: Option<u64>,
) -> Result<u64, String> {
    video_sequence::validate(project)?;
    if workspace.is_empty()
        || workspace.len() > 120
        || bindings.keys().any(|id| {
            !project.assets.iter().any(|a| a.id == *id)
                && !project.audio_sources.iter().any(|a| a.id == *id)
        })
    {
        return Err("Invalid project ownership or source references".into());
    }
    let data = serde_json::to_string(project).map_err(|e| e.to_string())?;
    let bindings = serde_json::to_string(bindings).map_err(|e| e.to_string())?;
    if let Some(revision) = expected {
        let count=db.execute("UPDATE workspace_video_projects SET title=?1,revision=revision+1,data=?2,bindings=?3,updated=unixepoch() WHERE workspace=?4 AND id=?5 AND revision=?6",params![project.title,data,bindings,workspace,project.id,revision]).map_err(|e|e.to_string())?;
        if count != 1 {
            return Err("Project changed elsewhere. Reopen it before editing further.".into());
        }
        Ok(revision + 1)
    } else {
        db.execute(
            "INSERT INTO workspace_video_projects VALUES(?1,?2,?3,1,?4,?5,unixepoch())",
            params![workspace, project.id, project.title, data, bindings],
        )
        .map_err(|e| e.to_string())?;
        Ok(1)
    }
}
fn registered_root(roots: &[String], bound: &str) -> Result<PathBuf, String> {
    let bound = fs::canonicalize(bound).map_err(|_| "Source folder is unavailable")?;
    if !roots
        .iter()
        .filter_map(|r| fs::canonicalize(r).ok())
        .any(|r| r == bound)
    {
        return Err(
            "Source folder is no longer in this workspace. Add it again or relink the video."
                .into(),
        );
    }
    Ok(bound)
}
pub(crate) fn source(
    roots: &[String],
    _project: &Sequence,
    bindings: &Bindings,
    asset: &crate::sequence_media::Asset,
) -> Result<(PathBuf, PathBuf), String> {
    source_for_open(roots, bindings, asset, None)
}
fn source_for_open(
    roots: &[String],
    bindings: &Bindings,
    asset: &crate::sequence_media::Asset,
    opening: Option<&video_project::OpeningVideo>,
) -> Result<(PathBuf, PathBuf), String> {
    let root = registered_root(
        roots,
        bindings
            .get(&asset.id)
            .ok_or("Relink this project's original video")?,
    )?;
    let file = crate::sequence_media::source_with_open_video(
        root.to_str().ok_or("Unsupported folder path")?,
        asset,
        || false,
        opening,
    )?;
    Ok((root, file))
}
fn standalone_audio_source(
    roots: &[String],
    bindings: &Bindings,
    asset: &video_sequence::AudioSource,
) -> Result<(PathBuf, PathBuf), String> {
    let root = registered_root(
        roots,
        bindings
            .get(&asset.id)
            .ok_or("Relink this project's original audio")?,
    )?;
    let path = video_probe::safe_audio_path(
        root.to_str().ok_or("Unsupported folder path")?,
        &root.join(&asset.relative_path).to_string_lossy(),
    )?;
    let (bytes, hash) = video_project::fingerprint(&path, || false)?;
    if bytes != asset.bytes || hash != asset.sha256 {
        return Err("Audio file differs from its saved fingerprint".into());
    }
    Ok((root, path))
}
fn loaded(roots: &[String], record: Record) -> Loaded {
    loaded_with_video(roots, record, None)
}
fn loaded_with_video(
    roots: &[String],
    record: Record,
    opening: Option<&video_project::OpeningVideo>,
) -> Loaded {
    let sources = record
        .project
        .assets
        .iter()
        .map(
            |asset| match source_for_open(roots, &record.bindings, asset, opening) {
                Ok((root, path)) => Source {
                    asset_id: asset.id.clone(),
                    root: Some(root.to_string_lossy().into_owned()),
                    path: Some(path.to_string_lossy().into_owned()),
                    status: "ready".into(),
                },
                Err(status) => Source {
                    asset_id: asset.id.clone(),
                    root: None,
                    path: None,
                    status,
                },
            },
        )
        .chain(record.project.audio_sources.iter().map(|asset| {
            match standalone_audio_source(roots, &record.bindings, asset) {
                Ok((root, path)) => Source {
                    asset_id: asset.id.clone(),
                    root: Some(root.to_string_lossy().into_owned()),
                    path: Some(path.to_string_lossy().into_owned()),
                    status: "ready".into(),
                },
                Err(status) => Source {
                    asset_id: asset.id.clone(),
                    root: None,
                    path: None,
                    status,
                },
            }
        }))
        .collect();
    Loaded {
        project: record.project,
        revision: record.revision,
        sources,
        transition_proposal: false,
    }
}
fn root_for_file(roots: &[String], path: &str) -> Result<(PathBuf, PathBuf), String> {
    let file = fs::canonicalize(path).map_err(|_| "Video is unavailable")?;
    let root = roots
        .iter()
        .filter_map(|r| fs::canonicalize(r).ok())
        .filter(|r| file.starts_with(r))
        .max_by_key(|r| r.components().count())
        .ok_or("Choose a video inside this workspace's folders")?;
    crate::safe_media_path(root.to_str().ok_or("Unsupported folder path")?, path)?;
    Ok((root, file))
}
fn root_for_audio_file(roots: &[String], path: &str) -> Result<(PathBuf, PathBuf), String> {
    let file = fs::canonicalize(path).map_err(|_| "Audio file is unavailable")?;
    let root = roots
        .iter()
        .filter_map(|entry| fs::canonicalize(entry).ok())
        .filter(|entry| file.starts_with(entry))
        .max_by_key(|entry| entry.components().count())
        .ok_or("Choose audio inside this workspace's folders")?;
    let file = video_probe::safe_audio_path(root.to_str().ok_or("Unsupported folder path")?, path)?;
    Ok((root, file))
}
fn bind_import(roots: &[String], project: &Sequence) -> Bindings {
    let mut bindings = Bindings::new();
    for asset in &project.assets {
        for root in roots {
            if !Path::new(root).join(&asset.relative_path).is_file() {
                continue;
            }
            let candidate = BTreeMap::from([(asset.id.clone(), root.clone())]);
            if source(roots, project, &candidate, asset).is_ok() {
                bindings.insert(asset.id.clone(), root.clone());
                break;
            }
        }
    }
    for asset in &project.audio_sources {
        for root in roots {
            let candidate = BTreeMap::from([(asset.id.clone(), root.clone())]);
            if standalone_audio_source(roots, &candidate, asset).is_ok() {
                bindings.insert(asset.id.clone(), root.clone());
                break;
            }
        }
    }
    bindings
}
fn new_record() -> Record {
    Record {
        project: Sequence {
            schema_version: 3,
            id: video_project::id(),
            title: "New video project".into(),
            assets: vec![],
            clips: vec![],
            output: video_project::Output {
                width: 1920,
                height: 1080,
                fit: "fit".into(),
            },
            frame_rate: 30,
            titles: vec![],
            audio_tracks: vec![],
            audio_sources: vec![],
            transitions: vec![],
        },
        revision: 0,
        bindings: Bindings::new(),
    }
}
fn matching_project(
    db: &Connection,
    workspace: &str,
    asset: &crate::sequence_media::Asset,
) -> Result<Option<Record>, String> {
    let mut query = db
        .prepare(&format!(
            "SELECT id FROM workspace_video_projects
             WHERE workspace=?1 AND {SINGLE_SOURCE_HASH}=?2
             ORDER BY updated DESC,rowid DESC"
        ))
        .map_err(|e| e.to_string())?;
    let ids = query
        .query_map(params![workspace, asset.sha256], |row| row.get::<_, String>(0))
        .map_err(|e| e.to_string())?;
    for id in ids {
        // The index only narrows the candidates. Always parse and validate the
        // stored project, then compare both identity fields before relinking.
        let record = read(db, workspace, &id.map_err(|e| e.to_string())?)?;
        if let [saved] = record.project.assets.as_slice() {
            if saved.sha256 == asset.sha256 && saved.bytes == asset.bytes {
                return Ok(Some(record));
            }
        }
    }
    Ok(None)
}

fn open_source(
    db: &Connection,
    engine: &Path,
    workspace: &str,
    roots: &[String],
    path: &str,
) -> Result<(Record, Option<video_project::OpeningVideo>), String> {
    let mut fresh = new_record();
    let opening = add_media(engine, roots, &mut fresh, &[path.into()], true)?;
    let asset = &fresh.project.assets[0];
    if let Some(mut existing) = matching_project(db, workspace, asset)? {
        let saved = &mut existing.project.assets[0];
        let root = fresh.bindings.get(&asset.id).unwrap();
        if saved.relative_path != asset.relative_path
            || existing.bindings.get(&saved.id) != Some(root)
        {
            saved.relative_path = asset.relative_path.clone();
            existing.bindings.insert(saved.id.clone(), root.clone());
            existing.revision = store(
                db,
                workspace,
                &existing.project,
                &existing.bindings,
                Some(existing.revision),
            )?;
        }
        return Ok((existing, opening));
    }
    fresh.revision = store(db, workspace, &fresh.project, &fresh.bindings, None)?;
    Ok((fresh, opening))
}
fn add_audio_files(
    engine: &Path,
    roots: &[String],
    record: &mut Record,
    paths: &[String],
) -> Result<(), String> {
    if paths.is_empty() || paths.len() > 8 {
        return Err("Choose 1–8 independent audio files".into());
    }
    let mut project = record.project.clone();
    let mut bindings = record.bindings.clone();
    for path in paths {
        let (root, file) = root_for_audio_file(roots, path)?;
        let safe = video_probe::safe_audio_path(
            root.to_str().ok_or("Unsupported folder path")?,
            file.to_str().ok_or("Unsupported audio path")?,
        )?;
        let info = video_probe::probe_audio_only(engine, &safe, || false)?;
        let (bytes, sha256) = video_project::fingerprint(&safe, || false)?;
        if project
            .audio_sources
            .iter()
            .any(|source| source.bytes == bytes && source.sha256 == sha256)
        {
            continue;
        }
        if project.audio_sources.len() >= 8 {
            return Err("A project can contain up to eight independent audio files".into());
        }
        let id = video_project::id();
        project.audio_sources.push(video_sequence::AudioSource {
            id: id.clone(),
            relative_path: safe
                .strip_prefix(&root)
                .map_err(|_| "Audio source is outside its workspace folder")?
                .to_str()
                .ok_or("Unsupported audio file name")?
                .replace('\\', "/"),
            sha256,
            bytes,
            info,
        });
        bindings.insert(id, root.to_string_lossy().into_owned());
    }
    video_sequence::validate(&project)?;
    record.project = project;
    record.bindings = bindings;
    Ok(())
}
fn add_files(
    engine: &Path,
    roots: &[String],
    record: &mut Record,
    paths: &[String],
) -> Result<(), String> {
    add_media(engine, roots, record, paths, false).map(|_| ())
}
fn add_media(
    engine: &Path,
    roots: &[String],
    record: &mut Record,
    paths: &[String],
    pin_video: bool,
) -> Result<Option<video_project::OpeningVideo>, String> {
    let mut opening = None;
    if paths.is_empty() || paths.len() > 50 {
        return Err("Choose 1–50 media files".into());
    }
    let mut project = record.project.clone();
    let mut bindings = record.bindings.clone();
    for path in paths {
        let (root, file) = root_for_file(roots, path)?;
        let asset = if crate::sequence_media::photo_extension(&file) {
            crate::sequence_media::new_photo(&root, &file)?
        } else {
            let file = crate::media_stream::validated_video(
                root.to_str().ok_or("Unsupported folder path")?,
                file.to_str().ok_or("Unsupported media path")?,
            )?;
            let info = video_probe::probe(engine, &file, || false)?;
            let library = root.to_str().ok_or("Unsupported folder path")?;
            let draft = if pin_video && paths.len() == 1 {
                let (draft, guard) = video_project::project_for_open(library, &file, info)?;
                opening = guard;
                draft
            } else {
                video_project::new_project(library, &file, info)?
            };
            draft.asset.into()
        };
        if project
            .assets
            .iter()
            .any(|a| a.bytes == asset.bytes && a.sha256 == asset.sha256)
        {
            continue;
        }
        if project.assets.is_empty() {
            let (width, height) = match &asset.media {
                crate::sequence_media::Media::Photo { width, height } => (*width, *height),
                crate::sequence_media::Media::Video { info } => {
                    if ((info.rotation_degrees / 90.0).round() as i64).rem_euclid(2) == 1 {
                        (info.height, info.width)
                    } else {
                        (info.width, info.height)
                    }
                }
            };
            project.output.width = if height > width { 1080 } else { 1920 };
            project.output.height = if height > width { 1920 } else { 1080 };
            project.title = file
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .chars()
                .take(80)
                .collect();
        }
        bindings.insert(asset.id.clone(), root.to_string_lossy().into_owned());
        project.clips.push(video_sequence::default_clip(&asset)?);
        project.assets.push(asset);
    }
    video_sequence::validate(&project)?;
    record.project = project;
    record.bindings = bindings;
    Ok(opening)
}
/// Copies legacy drafts once, in one transaction, preserving the legacy documents and revisions.
fn migrate_legacy(
    db: &Connection,
    workspace: &str,
    roots: &[String],
) -> Result<Vec<String>, String> {
    let mut warnings = vec![];
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    for (kind, table) in [("single", "projects"), ("sequence", "video_sequences")] {
        let mut query = tx
            .prepare(&format!(
                "SELECT old.id,old.root,old.data FROM {table} AS old
                 WHERE NOT EXISTS (
                     SELECT 1 FROM workspace_video_migrations AS m
                     WHERE m.workspace=?1 AND m.kind=?2 AND m.legacy_id=old.id
                 )
                 ORDER BY old.updated,old.rowid"
            ))
            .map_err(|e| e.to_string())?;
        let rows = query
            .query_map(params![workspace, kind], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (legacy_id, root, data) = row.map_err(|e| e.to_string())?;
            if registered_root(roots, &root).is_err() {
                continue;
            }
            let mut project = match video_sequence::parse(data.as_bytes()) {
                Ok(project) => project,
                Err(error) => {
                    warnings.push(format!("An older {kind} draft ({legacy_id}) was kept unchanged and could not be copied: {error}"));
                    continue;
                }
            };
            let legacy_document_id = project.id.clone();
            project.id = video_project::id();
            let bindings = project
                .assets
                .iter()
                .map(|a| (a.id.clone(), root.clone()))
                .collect();
            store(&tx, workspace, &project, &bindings, None)?;
            let history_sql = if kind == "single" {
                "SELECT revision,saved_at,data FROM project_history WHERE project_id=?1 ORDER BY id DESC LIMIT 20"
            } else {
                "SELECT revision,NULL,data FROM video_sequence_history WHERE project_id=?1 ORDER BY id DESC LIMIT 20"
            };
            let mut history = tx.prepare(history_sql).map_err(|e| e.to_string())?;
            let rows = history
                .query_map([&legacy_id], |r| {
                    Ok((
                        r.get::<_, Option<u64>>(0)?,
                        r.get::<_, Option<i64>>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })
                .map_err(|e| e.to_string())?;
            let snapshots = rows
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            for (revision, saved_at, data) in snapshots.into_iter().rev() {
                let mut snapshot = match video_sequence::parse(data.as_bytes()) {
                    Ok(p) if p.id == legacy_document_id => p,
                    _ => {
                        warnings.push(format!("A previous save for older {kind} draft ({legacy_id}) could not be copied; its original was kept."));
                        continue;
                    }
                };
                snapshot.id = project.id.clone();
                let bindings: Bindings = snapshot
                    .assets
                    .iter()
                    .map(|a| (a.id.clone(), root.clone()))
                    .collect();
                tx.execute("INSERT INTO workspace_video_history(workspace,project_id,revision,data,bindings,saved_at) VALUES(?1,?2,?3,?4,?5,?6)",params![workspace,project.id,revision,serde_json::to_string(&snapshot).map_err(|e|e.to_string())?,serde_json::to_string(&bindings).map_err(|e|e.to_string())?,saved_at]).map_err(|e|e.to_string())?;
            }

            tx.execute(
                "INSERT INTO workspace_video_migrations VALUES(?1,?2,?3,?4)",
                params![workspace, kind, legacy_id, project.id],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(warnings)
}
#[tauri::command]
pub async fn workspace_video_projects(workspace_id: String) -> Result<ProjectList, String> {
    tauri::async_runtime::spawn_blocking(move||{
        let roots=user_data::workspace_roots(&workspace_id)?;let db=database()?;let warnings=migrate_legacy(&db,&workspace_id,&roots)?;
        let mut q=db.prepare("SELECT id,title FROM workspace_video_projects WHERE workspace=?1 ORDER BY updated DESC,rowid DESC LIMIT 100").map_err(|e|e.to_string())?;
        let rows=q.query_map([workspace_id],|r|Ok(video_project::RecentProject{id:r.get(0)?,title:r.get(1)?})).map_err(|e|e.to_string())?;
        let projects=rows.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
        Ok(ProjectList{projects,warnings})
    }).await.map_err(|e|e.to_string())?
}
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    OpenSource {
        path: String,
    },
    Create {
        paths: Vec<String>,
    },
    Load {
        id: String,
    },
    Import {
        path: String,
    },
    Add {
        id: String,
        paths: Vec<String>,
        expected_revision: u64,
    },
    AddAudio {
        id: String,
        paths: Vec<String>,
        expected_revision: u64,
    },
    RemoveAsset {
        id: String,
        asset_id: String,
        expected_revision: u64,
    },
    Relink {
        id: String,
        asset_id: String,
        path: String,
        expected_revision: u64,
    },
    Recover {
        id: String,
        history_id: i64,
        expected_revision: u64,
    },
}
#[tauri::command]
pub async fn edit_workspace_video_project(
    app: tauri::AppHandle,
    workspace_id: String,
    action: Action,
) -> Result<Loaded, String> {
    let engine = video_engine::directory(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let settings = user_data::database()?;
        let roots = user_data::workspace_roots_from(&settings, &workspace_id)?;
        let db = database()?;
        transitions::check_namespace(&db)?;
        let mut opening = None;
        let _priority =
            matches!(&action, Action::OpenSource { .. }).then(crate::ai_work_gate::media_priority);
        let record = match action {
            Action::OpenSource { path } => {
                migrate_legacy(&db, &workspace_id, &roots)?;
                let (record, guard) = open_source(&db, &engine, &workspace_id, &roots, &path)?;
                opening = guard;
                record
            }
            Action::Create { paths } => {
                let mut record = new_record();
                add_files(&engine, &roots, &mut record, &paths)?;
                record.revision =
                    store(&db, &workspace_id, &record.project, &record.bindings, None)?;
                record
            }
            Action::Load { id } => read(&db, &workspace_id, &id)?,
            Action::Import { path } => {
                let mut bytes = vec![];
                fs::File::open(path)
                    .map_err(|e| e.to_string())?
                    .take((transitions::MAX_PORTABLE + 1) as u64)
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                if bytes.len() > transitions::MAX_PORTABLE {
                    return Err("Project copy exceeds its size budget".into());
                }
                if transitions::is_portable_project(&bytes)? {
                    transitions::import_project_copy(&settings, &db, &workspace_id, &roots, &bytes)?
                } else {
                    let mut project = video_sequence::parse(&bytes)?;
                    project.id = video_project::id();
                    let bindings = bind_import(&roots, &project);
                    let revision = store(&db, &workspace_id, &project, &bindings, None)?;
                    Record {
                        project,
                        revision,
                        bindings,
                    }
                }
            }
            Action::Recover {
                id,
                history_id,
                expected_revision,
            } => recover(&db, &workspace_id, &id, history_id, expected_revision)?,
            action => {
                let (id, expected) = match &action {
                    Action::Add {
                        id,
                        expected_revision,
                        ..
                    }
                    | Action::AddAudio {
                        id,
                        expected_revision,
                        ..
                    }
                    | Action::RemoveAsset {
                        id,
                        expected_revision,
                        ..
                    }
                    | Action::Relink {
                        id,
                        expected_revision,
                        ..
                    } => (id, *expected_revision),
                    _ => unreachable!(),
                };
                let mut record = read(&db, &workspace_id, id)?;
                transitions::has_saved_proposal(&db, &workspace_id, id)?;
                if record.revision != expected {
                    return Err(
                        "Project changed elsewhere. Reopen before changing its sources.".into(),
                    );
                }
                match action {
                    Action::Add { paths, .. } => add_files(&engine, &roots, &mut record, &paths)?,
                    Action::AddAudio { paths, .. } => {
                        add_audio_files(&engine, &roots, &mut record, &paths)?
                    }
                    Action::RemoveAsset { asset_id, .. } => {
                        record.project.clips.retain(|c| c.asset_id != asset_id);
                        // A removed source may delete the clip on either side of a cut.
                        // Retain only transition pairs that remain exactly adjacent.
                        let adjacent: Vec<(String, String)> = record
                            .project
                            .clips
                            .windows(2)
                            .map(|pair| (pair[0].id.clone(), pair[1].id.clone()))
                            .collect();
                        record.project.transitions.retain(|transition| {
                            adjacent.iter().any(|(from, to)| {
                                from == &transition.from_clip_id && to == &transition.to_clip_id
                            })
                        });
                        record
                            .project
                            .audio_tracks
                            .retain(|track| track.asset_id != asset_id);
                        record.project.audio_sources.retain(|a| a.id != asset_id);
                        record.project.assets.retain(|a| a.id != asset_id);
                        record.bindings.remove(&asset_id);
                    }
                    Action::Relink { asset_id, path, .. } => {
                        let (root, file) = if record
                            .project
                            .audio_sources
                            .iter()
                            .any(|asset| asset.id == asset_id)
                        {
                            root_for_audio_file(&roots, &path)?
                        } else {
                            root_for_file(&roots, &path)?
                        };
                        let relative_path = file
                            .strip_prefix(&root)
                            .map_err(|e| e.to_string())?
                            .to_string_lossy()
                            .replace('\\', "/");
                        if let Some(asset) =
                            record.project.assets.iter_mut().find(|a| a.id == asset_id)
                        {
                            asset.relative_path = relative_path;
                            record
                                .bindings
                                .insert(asset_id.clone(), root.to_string_lossy().into_owned());
                            source(
                                &roots,
                                &record.project,
                                &record.bindings,
                                record
                                    .project
                                    .assets
                                    .iter()
                                    .find(|a| a.id == asset_id)
                                    .unwrap(),
                            )?;
                        } else {
                            let asset = record
                                .project
                                .audio_sources
                                .iter_mut()
                                .find(|a| a.id == asset_id)
                                .ok_or("Source no longer in project")?;
                            asset.relative_path = relative_path;
                            record
                                .bindings
                                .insert(asset_id.clone(), root.to_string_lossy().into_owned());
                            standalone_audio_source(
                                &roots,
                                &record.bindings,
                                record
                                    .project
                                    .audio_sources
                                    .iter()
                                    .find(|a| a.id == asset_id)
                                    .unwrap(),
                            )?;
                        }
                    }
                    _ => unreachable!(),
                }
                record.revision = store(
                    &db,
                    &workspace_id,
                    &record.project,
                    &record.bindings,
                    Some(expected),
                )?;
                record
            }
        };
        let has_proposal = transitions::has_saved_proposal(&db, &workspace_id, &record.project.id)?;
        let mut result = loaded_with_video(&roots, record, opening.as_ref());
        result.transition_proposal = has_proposal;
        Ok(result)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn save_workspace_video_project(
    workspace_id: String,
    project: Sequence,
    expected_revision: u64,
) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || {
        user_data::workspace_roots(&workspace_id)?;
        let db = database()?;
        let before = read(&db, &workspace_id, &project.id)?;
        transitions::has_saved_proposal(&db, &workspace_id, &project.id)?;
        if before.project.assets != project.assets
            || before.project.audio_sources != project.audio_sources
        {
            return Err("Change source videos through Add, Remove or Relink".into());
        }
        store(
            &db,
            &workspace_id,
            &project,
            &before.bindings,
            Some(expected_revision),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn workspace_video_history(
    workspace_id: String,
    id: String,
) -> Result<Vec<PreviousSave>, String> {
    tauri::async_runtime::spawn_blocking(move||{
        user_data::workspace_roots(&workspace_id)?;let db=database()?;read(&db,&workspace_id,&id)?;
        let mut q=db.prepare("SELECT id,revision,saved_at,data FROM workspace_video_history WHERE workspace=?1 AND project_id=?2 ORDER BY id DESC LIMIT 20").map_err(|e|e.to_string())?;
        let rows=q.query_map(params![workspace_id,id],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,Option<u64>>(1)?,r.get::<_,Option<i64>>(2)?,r.get::<_,String>(3)?))).map_err(|e|e.to_string())?;
        rows.map(|row|{let(id,revision,saved_at,data)=row.map_err(|e|e.to_string())?;let p=video_sequence::parse(data.as_bytes())?;
            Ok(PreviousSave{id,revision,saved_at,title:p.title,clips:p.clips.len(),duration_seconds:p.clips.iter().map(|c|Ok(c.source_out.seconds()?-c.source_in.seconds()?)).collect::<Result<Vec<f64>,String>>()?.iter().sum()})
        }).collect()
    }).await.map_err(|e|e.to_string())?
}
fn render_snapshot(
    db: &Connection,
    workspace: &str,
    roots: &[String],
    id: &str,
    expected: u64,
) -> Result<crate::video_sequence_render::Snapshot, String> {
    let record = read(db, workspace, id)?;
    if record.revision != expected {
        return Err("Project changed elsewhere. Reopen before rendering.".into());
    }
    let snapshot = resolve_snapshot(record, roots)?;
    snapshot.validate()?;
    Ok(snapshot)
}
fn resolve_snapshot(
    record: Record,
    roots: &[String],
) -> Result<crate::video_sequence_render::Snapshot, String> {
    let mut bindings = BTreeMap::new();
    for asset in &record.project.assets {
        if !record.project.clips.iter().any(|c| c.asset_id == asset.id)
            && !record
                .project
                .audio_tracks
                .iter()
                .any(|t| t.asset_id == asset.id)
        {
            continue;
        }
        let root = registered_root(
            roots,
            record
                .bindings
                .get(&asset.id)
                .ok_or("Relink every timeline source before rendering")?,
        )?;
        bindings.insert(asset.id.clone(), root.to_string_lossy().into_owned());
    }
    for source in &record.project.audio_sources {
        let root = registered_root(
            roots,
            record
                .bindings
                .get(&source.id)
                .ok_or("Relink every independent audio source before rendering")?,
        )?;
        bindings.insert(source.id.clone(), root.to_string_lossy().into_owned());
    }
    let snapshot = crate::video_sequence_render::Snapshot {
        transition: None,
        project: record.project,
        roots: bindings,
    };
    Ok(snapshot)
}
#[tauri::command]
pub fn start_workspace_video_preview(
    app: tauri::AppHandle,
    jobs: tauri::State<'_, crate::video_preview::PreviewJobs>,
    workspace_id: String,
    id: String,
    expected_revision: u64,
) -> Result<String, String> {
    let _admission = jobs.render_work.begin()?;
    let roots = user_data::workspace_roots(&workspace_id)?;
    let snapshot = render_snapshot(&database()?, &workspace_id, &roots, &id, expected_revision)?;
    crate::video_preview::start_sequence_preview(app, jobs, snapshot)
}
#[tauri::command]
pub fn start_workspace_video_export(
    app: tauri::AppHandle,
    jobs: tauri::State<'_, crate::video_export::ExportJobs>,
    previews: tauri::State<'_, crate::video_preview::PreviewJobs>,
    workspace_id: String,
    id: String,
    expected_revision: u64,
    options: crate::video_export::Options,
) -> Result<String, String> {
    let _admission = previews.render_work.begin()?;
    let roots = user_data::workspace_roots(&workspace_id)?;
    let snapshot = render_snapshot(&database()?, &workspace_id, &roots, &id, expected_revision)?;
    crate::video_export::start_sequence_export(app, jobs, previews, snapshot, options)
}
fn recover(
    db: &Connection,
    workspace: &str,
    id: &str,
    history_id: i64,
    expected: u64,
) -> Result<Record, String> {
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    let current = read(&tx, workspace, id)?;
    if current.revision != expected {
        return Err("Project changed elsewhere. Refresh history before recovering.".into());
    }
    let row:Option<(String,String)>=tx.query_row("SELECT data,bindings FROM workspace_video_history WHERE id=?1 AND workspace=?2 AND project_id=?3",params![history_id,workspace,id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(|e|e.to_string())?;
    let (data, bindings) = row.ok_or("Previous save is no longer available in this project")?;
    let mut project = video_sequence::parse(data.as_bytes())?;
    if project.id != id {
        return Err("Previous save does not belong to this project".into());
    }
    project.id = video_project::id();
    project.title = project.title.chars().take(180).collect::<String>() + " (recovered copy)";
    let mut bindings: Bindings =
        serde_json::from_str(&bindings).map_err(|_| "Invalid saved source references")?;
    // Historical edits should keep a currently verified relink to the same original bytes.
    for asset in &mut project.assets {
        if let Some(now) = current
            .project
            .assets
            .iter()
            .find(|a| a.id == asset.id && a.sha256 == asset.sha256 && a.bytes == asset.bytes)
        {
            *asset = now.clone();
            if let Some(root) = current.bindings.get(&asset.id) {
                bindings.insert(asset.id.clone(), root.clone());
            }
        }
    }
    let revision = store(&tx, workspace, &project, &bindings, None)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(Record {
        project,
        revision,
        bindings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    include!("phase_j_workspace_admission_tests.rs");
    include!("video_source_lookup_tests.rs");

    #[cfg(windows)]
    #[test]
    #[ignore = "requires a generated video in an isolated temporary folder"]
    fn opening_video_profile() {
        let root = PathBuf::from(std::env::var_os("OPENPHOTO_TEST_VIDEO_DIR").unwrap());
        let path = root.join("motion.mp4");
        let roots = vec![root.to_string_lossy().into_owned()];
        let engine = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/video-engine");
        let db = db();
        for reuse in [false, true, true, false] {
            let start = std::time::Instant::now();
            let (record, pin) =
                open_source(&db, &engine, "fixture", &roots, path.to_str().unwrap()).unwrap();
            let verified = start.elapsed();
            let asset = &record.project.assets[0];
            assert!(pin
                .as_ref()
                .unwrap()
                .matches(&path, asset.bytes, &asset.sha256));
            let pin = if reuse { pin } else { None };
            let result = loaded_with_video(&roots, record, pin.as_ref());
            assert_eq!(result.sources[0].status, "ready");
            println!(
                "reuse={reuse} first={verified:?} total={:?}",
                start.elapsed()
            );
        }
    }
    #[test]
    fn still_projects_roundtrip_duration_relink_history_and_failed_batches_without_changing_sources(
    ) {
        let root = std::env::temp_dir().join(format!("workspace-photo-{}", video_project::id()));
        fs::create_dir(&root).unwrap();
        let file = root.join("still 世界.png");
        image::RgbImage::from_pixel(32, 48, image::Rgb([255, 255, 0]))
            .save(&file)
            .unwrap();
        let before = fs::read(&file).unwrap();
        let roots = vec![root.to_string_lossy().into_owned()];
        let db = db();
        let mut record = new_record();
        add_files(
            Path::new("unused-engine"),
            &roots,
            &mut record,
            &[file.to_string_lossy().into_owned()],
        )
        .unwrap();
        assert!(record.project.assets[0].is_photo());
        assert_eq!(record.project.output.width, 1080);
        assert_eq!(record.project.clips[0].source_out.seconds().unwrap(), 3.0);
        record.revision = store(&db, "w", &record.project, &record.bindings, None).unwrap();
        let saved = record.project.clone();
        assert!(add_files(
            Path::new("unused-engine"),
            &roots,
            &mut record,
            &[
                file.to_string_lossy().into_owned(),
                root.join("missing.png").to_string_lossy().into_owned()
            ]
        )
        .is_err());
        assert_eq!(record.project, saved);
        record.project.clips[0].source_out =
            video_project::VideoTime::from_seconds(0.2, "1/1000000").unwrap();
        record.revision = store(&db, "w", &record.project, &record.bindings, Some(1)).unwrap();
        assert_eq!(
            read(&db, "w", &record.project.id).unwrap().project,
            record.project
        );
        let moved = root.join("moved.png");
        fs::rename(&file, &moved).unwrap();
        assert!(
            loaded(&roots, read(&db, "w", &record.project.id).unwrap()).sources[0]
                .path
                .is_none()
        );
        record.project.assets[0].relative_path = "moved.png".into();
        assert!(source(
            &roots,
            &record.project,
            &record.bindings,
            &record.project.assets[0]
        )
        .is_ok());
        let original = record.project.assets[0].sha256.clone();
        fs::write(&moved, b"different bytes").unwrap();
        assert!(source(
            &roots,
            &record.project,
            &record.bindings,
            &record.project.assets[0]
        )
        .is_err());
        assert_eq!(record.project.assets[0].sha256, original);
        fs::write(&moved, before).unwrap();
        assert!(source(
            &roots,
            &record.project,
            &record.bindings,
            &record.project.assets[0]
        )
        .is_ok());
        fs::remove_dir_all(root).unwrap();
    }
    pub(super) fn fixture() -> (PathBuf, Record) {
        let root = std::env::temp_dir().join(format!("workspace-project-{}", video_project::id()));
        fs::create_dir(&root).unwrap();
        let file = root.join("source.mp4");
        fs::write(&file, b"original unchanged").unwrap();
        let info=video_probe::parse_probe(br#"{"streams":[{"index":0,"codec_type":"video","codec_name":"h264","width":96,"height":64,"time_base":"1/90000"}],"format":{"duration":"2"}}"#).unwrap();
        let project = video_sequence::migrate(
            video_project::new_project(root.to_str().unwrap(), &file, info).unwrap(),
        )
        .unwrap();
        let bindings = BTreeMap::from([(
            project.assets[0].id.clone(),
            root.to_string_lossy().into_owned(),
        )]);
        (
            root,
            Record {
                project,
                revision: 1,
                bindings,
            },
        )
    }
    pub(super) fn db() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE projects(id TEXT PRIMARY KEY,root TEXT,title TEXT,revision INTEGER,data TEXT,updated INTEGER); CREATE TABLE project_history(id INTEGER PRIMARY KEY,project_id TEXT,revision INTEGER,saved_at INTEGER,data TEXT)").unwrap();
        initialize(&db).unwrap();
        db
    }
    #[test]
    fn workspace_ownership_survives_offline_sources_and_rejects_cross_workspace_and_stale_saves() {
        let (root, mut record) = fixture();
        let db = db();
        let id = record.project.id.clone();
        store(&db, "one", &record.project, &record.bindings, None).unwrap();
        assert!(read(&db, "two", &id).is_err());
        record.project.title = "Saved edit".into();
        assert_eq!(
            store(&db, "one", &record.project, &record.bindings, Some(1)).unwrap(),
            2
        );
        assert!(store(&db, "one", &record.project, &record.bindings, Some(1)).is_err());
        let restored = loaded(&[], read(&db, "one", &id).unwrap());
        assert_eq!(restored.project.title, "Saved edit");
        assert!(restored.sources[0].path.is_none());
        assert_eq!(
            fs::read(root.join("source.mp4")).unwrap(),
            b"original unchanged"
        );
        fs::remove_dir_all(root).unwrap();
        assert_eq!(read(&db, "one", &id).unwrap().project.title, "Saved edit");
    }
    #[test]
    fn render_snapshots_require_current_owner_revision_registered_source_and_nonempty_timeline() {
        let (root, mut record) = fixture();
        let db = db();
        let workspace = "one";
        let roots = vec![root.to_string_lossy().into_owned()];
        store(&db, workspace, &record.project, &record.bindings, None).unwrap();
        let id = record.project.id.clone();
        let snapshot = render_snapshot(&db, workspace, &roots, &id, 1).unwrap();
        assert_eq!(snapshot.project.clips, record.project.clips);
        assert!(render_snapshot(&db, "other", &roots, &id, 1).is_err());
        assert!(render_snapshot(&db, workspace, &[], &id, 1).is_err());
        assert!(render_snapshot(&db, workspace, &roots, &id, 2).is_err());
        record.project.clips.clear();
        store(&db, workspace, &record.project, &record.bindings, Some(1)).unwrap();
        assert!(render_snapshot(&db, workspace, &roots, &id, 2).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn local_bindings_cannot_grant_access_outside_the_registered_workspace() {
        let (root, record) = fixture();
        let (other, _) = fixture();
        assert!(source(
            &[other.to_string_lossy().into_owned()],
            &record.project,
            &record.bindings,
            &record.project.assets[0]
        )
        .is_err());
        assert!(source(
            &[root.to_string_lossy().into_owned()],
            &record.project,
            &record.bindings,
            &record.project.assets[0]
        )
        .is_ok());
        fs::write(root.join("source.mp4"), b"different original").unwrap();
        assert!(source(
            &[root.to_string_lossy().into_owned()],
            &record.project,
            &record.bindings,
            &record.project.assets[0]
        )
        .is_err());
        assert!(root_for_file(
            &[other.to_string_lossy().into_owned()],
            root.join("source.mp4").to_str().unwrap()
        )
        .is_err());
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(other).unwrap();
    }
    #[test]
    fn copies_both_legacy_formats_once_without_modifying_drafts_or_requiring_sources_to_load() {
        let (root, record) = fixture();
        let db = db();
        let roots = vec![root.to_string_lossy().into_owned()];
        let key = fs::canonicalize(&root)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let legacy = video_sequence::single(
            &record.project,
            &record.project.assets[0],
            record.project.clips[0].clone(),
        )
        .unwrap();
        let single = serde_json::to_string(&legacy).unwrap();
        let mut old_multi = serde_json::to_value(&record.project).unwrap();
        old_multi["schema_version"] = serde_json::json!(2);
        for asset in old_multi["assets"].as_array_mut().unwrap() {
            let fields = asset.as_object_mut().unwrap();
            let media = fields.remove("media").unwrap();
            fields.insert("info".into(), media["info"].clone());
        }
        let multi = serde_json::to_string(&old_multi).unwrap();
        db.execute(
            "INSERT INTO projects VALUES('old-single',?1,'legacy',7,?2,0)",
            params![key, single],
        )
        .unwrap();
        db.execute(
            "INSERT INTO video_sequences VALUES('old-multi',?1,'legacy',9,?2,0)",
            params![key, multi],
        )
        .unwrap();
        db.execute(
            "INSERT INTO projects VALUES('unreadable',?1,'kept',1,'invalid-json',0)",
            [key],
        )
        .unwrap();
        db.execute("INSERT INTO project_history(project_id,revision,saved_at,data) VALUES('old-single',NULL,NULL,?1)",[&single]).unwrap();
        db.execute(
            "INSERT INTO video_sequence_history(project_id,revision,data) VALUES('old-multi',8,?1)",
            [&multi],
        )
        .unwrap();
        let warnings = migrate_legacy(&db, "workspace", &roots).unwrap();
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("kept unchanged"));
        let count: i64 = db
            .query_row("SELECT count(*) FROM workspace_video_history", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(count, 2);
        let (history_id,project_id):(i64,String)=db.query_row("SELECT id,project_id FROM workspace_video_history WHERE revision IS NULL AND saved_at IS NULL",[],|r|Ok((r.get(0)?,r.get(1)?))).unwrap();
        let branch = recover(&db, "workspace", &project_id, history_id, 1).unwrap();
        assert_eq!(branch.project.clips, record.project.clips);
        db.execute(
            "DELETE FROM workspace_video_projects WHERE id=?1",
            [branch.project.id],
        )
        .unwrap();

        migrate_legacy(&db, "workspace", &roots).unwrap();
        let count: i64 = db
            .query_row("SELECT count(*) FROM workspace_video_projects", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(count, 2);
        let unchanged: String = db
            .query_row("SELECT data FROM projects WHERE id='old-single'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(unchanged, single);
        let unchanged: String = db
            .query_row(
                "SELECT data FROM video_sequences WHERE id='old-multi'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(unchanged, multi);
        migrate_legacy(&db, "unrelated", &[]).unwrap();
        let count: i64 = db
            .query_row(
                "SELECT count(*) FROM workspace_video_projects WHERE workspace='unrelated'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn recovery_keeps_current_verified_relink_for_the_same_original() {
        let (root, mut record) = fixture();
        let db = db();
        store(&db, "one", &record.project, &record.bindings, None).unwrap();
        fs::rename(root.join("source.mp4"), root.join("moved.mp4")).unwrap();
        record.project.assets[0].relative_path = "moved.mp4".into();
        store(&db, "one", &record.project, &record.bindings, Some(1)).unwrap();
        let history: i64 = db
            .query_row("SELECT max(id) FROM workspace_video_history", [], |r| {
                r.get(0)
            })
            .unwrap();
        let copy = recover(&db, "one", &record.project.id, history, 2).unwrap();
        assert_eq!(copy.project.assets[0].relative_path, "moved.mp4");
        assert!(
            loaded(&[root.to_string_lossy().into_owned()], copy).sources[0]
                .path
                .is_some()
        );
        assert_eq!(read(&db, "one", &record.project.id).unwrap().revision, 2);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn bounded_history_recovers_as_a_new_branch_and_rejects_wrong_owner_project_and_revision() {
        let (root, mut record) = fixture();
        let db = db();
        let id = record.project.id.clone();
        store(&db, "one", &record.project, &record.bindings, None).unwrap();
        for revision in 1..=25 {
            record.project.title = format!("Edit {revision}");
            store(
                &db,
                "one",
                &record.project,
                &record.bindings,
                Some(revision),
            )
            .unwrap();
        }
        let (count, history_id): (i64, i64) = db
            .query_row(
                "SELECT count(*),max(id) FROM workspace_video_history",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(count, 20);
        assert!(recover(&db, "two", &id, history_id, 26).is_err());
        assert!(recover(&db, "one", &id, history_id, 25).is_err());
        let mut other = record.project.clone();
        other.id = video_project::id();
        store(&db, "one", &other, &record.bindings, None).unwrap();
        assert!(recover(&db, "one", &other.id, history_id, 1).is_err());
        let restored = recover(&db, "one", &id, history_id, 26).unwrap();
        assert_ne!(restored.project.id, id);
        assert_eq!(restored.project.title, "Edit 24 (recovered copy)");
        assert_eq!(restored.bindings, record.bindings);
        assert_eq!(read(&db, "one", &id).unwrap().project.title, "Edit 25");
        assert_eq!(restored.revision, 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn short_cross_folder_imports_bind_each_source_deduplicate_and_rollback_a_bad_batch() {
        use std::{ffi::OsString, time::Duration};
        let (root, mut record) = fixture();
        let (second, _) = fixture();
        let engine = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/video-engine");
        let ffmpeg = video_engine::tool(&engine, "ffmpeg").unwrap();
        let mut paths = vec![];
        for (folder, color) in [(&root, "red"), (&second, "blue")] {
            let path = folder.join("short video.mp4");
            let mut args: Vec<OsString> = [
                "-nostdin",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                &format!("color={color}:size=96x64:rate=30:duration=0.2"),
                "-an",
                "-c:v",
                "libopenh264",
                "-b:v",
                "100000",
            ]
            .into_iter()
            .map(Into::into)
            .collect();
            args.push(path.clone().into());
            video_engine::run(
                &ffmpeg,
                &args.iter().map(OsString::as_os_str).collect::<Vec<_>>(),
                Duration::from_secs(30),
            )
            .unwrap();
            paths.push(path.to_string_lossy().into_owned());
        }
        let roots = vec![
            root.to_string_lossy().into_owned(),
            second.to_string_lossy().into_owned(),
        ];
        record.project.assets.clear();
        record.project.clips.clear();
        record.bindings.clear();
        add_files(&engine, &roots, &mut record, &paths).unwrap();
        assert_eq!(record.project.assets.len(), 2);
        for asset in &record.project.assets {
            assert!(source(&roots, &record.project, &record.bindings, asset).is_ok());
        }
        let project = record.project.clone();
        let bindings = record.bindings.clone();
        add_files(&engine, &roots, &mut record, &paths).unwrap();
        assert_eq!(record.project, project);
        assert!(add_files(
            &engine,
            &roots,
            &mut record,
            &[
                paths[0].clone(),
                root.join("source.mp4").to_string_lossy().into_owned()
            ]
        )
        .is_err());
        assert_eq!(record.project, project);
        assert_eq!(record.bindings, bindings);
        let db = db();
        store(&db, "workspace", &record.project, &record.bindings, None).unwrap();
        let reopened = loaded(&roots, read(&db, "workspace", &project.id).unwrap());
        assert!(reopened.sources.iter().all(|s| s.path.is_some()));
        assert_ne!(reopened.sources[0].root, reopened.sources[1].root);
        let portable = serde_json::to_vec(&project).unwrap();
        assert!(!String::from_utf8_lossy(&portable).contains("workspace-project-"));
        let imported = video_sequence::parse(&portable).unwrap();
        let resolved = bind_import(&roots, &imported);
        assert_eq!(resolved.len(), 2);
        for asset in &imported.assets {
            assert!(source(&roots, &imported, &resolved, asset).is_ok());
        }
        assert!(bind_import(&[], &imported).is_empty());

        let (mut one, guard) = open_source(&db, &engine, "workspace", &roots, &paths[0]).unwrap();
        let pin = guard.as_ref().expect("local video should be pinned");
        let asset = &one.project.assets[0];
        assert!(pin.matches(Path::new(&paths[0]), asset.bytes, &asset.sha256));
        assert!(!pin.matches(Path::new(&paths[1]), asset.bytes, &asset.sha256));
        assert!(!pin.matches(Path::new(&paths[0]), asset.bytes, "wrong hash"));
        assert!(fs::OpenOptions::new().write(true).open(&paths[0]).is_err());
        drop(guard);
        let writer = fs::OpenOptions::new().write(true).open(&paths[0]).unwrap();
        let (shared, guard) = open_source(&db, &engine, "workspace", &roots, &paths[0]).unwrap();
        assert!(guard.is_none());
        drop(writer);
        assert!(loaded(&roots, shared).sources[0].path.is_some());
        one.project.clips[0].edits.gain_percent = 75;
        store(&db, "workspace", &one.project, &one.bindings, Some(1)).unwrap();
        let (resumed, _) = open_source(&db, &engine, "workspace", &roots, &paths[0]).unwrap();
        assert_eq!(resumed.project.id, one.project.id);
        assert_eq!(resumed.project.clips[0].edits.gain_percent, 75);
        let moved = second.join("moved short.mp4");
        fs::copy(&paths[0], &moved).unwrap();
        let (relinked, _) =
            open_source(&db, &engine, "workspace", &roots, moved.to_str().unwrap()).unwrap();
        assert_eq!(relinked.project.id, one.project.id);
        assert_eq!(relinked.revision, 3);
        let snapshot = render_snapshot(&db, "workspace", &roots, &one.project.id, 3).unwrap();
        let (render_root, snapshot) = snapshot.single(0).unwrap();
        assert_eq!(
            fs::canonicalize(render_root).unwrap(),
            fs::canonicalize(&second).unwrap()
        );
        assert_eq!(snapshot.clips[0].edits.gain_percent, 75);

        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(second).unwrap();
    }
}
