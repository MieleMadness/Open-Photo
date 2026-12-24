//! Workspace-owned, resumable local AI work. Only saved media snapshots feed this queue.
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    time::{Duration, Instant, UNIX_EPOCH},
};

type Media = (String, String, i64, u64, String);
type States = HashMap<Media, (usize, bool)>;

#[derive(Clone, PartialEq)]
struct Config {
    workspace: String,
    enabled: bool,
    device: String,
    engine: Option<std::path::PathBuf>,
}
#[derive(Default)]
struct Control {
    config: Option<Config>,
    generation: u64,
    running: bool,
    error: Option<String>,
    revision: u64,
    snapshot: Option<(String, Arc<Vec<Media>>)>,
    /// Average milliseconds per finished item, by service, for this app run.
    pace: HashMap<String, f64>,
    /// When the last full report finished, and how long it took.
    reported: Option<(Instant, Duration)>,
}
impl Control {
    fn record_pace(&mut self, service: &str, spent: Duration) {
        let spent = spent.as_secs_f64() * 1000.0;
        self.pace
            .entry(service.to_owned())
            .and_modify(|average| *average += (spent - *average) * 0.1)
            .or_insert(spent);
    }
}
#[derive(Clone, Default)]
pub struct AiIndexState(Arc<Mutex<Control>>);
#[derive(Clone)]
pub(crate) struct GenerationFence {
    state: AiIndexState,
    generation: u64,
}
impl GenerationFence {
    #[cfg(test)]
    pub(crate) fn with_test_control_lock<T>(&self, action: impl FnOnce() -> T) -> T {
        let _control = self.state.0.lock().unwrap();
        action()
    }
    fn new(state: &AiIndexState, generation: u64) -> Self {
        Self {
            state: state.clone(),
            generation,
        }
    }
    pub(crate) fn cancelled(&self) -> bool {
        self.state
            .0
            .lock()
            .map_or(true, |c| c.generation != self.generation)
    }
    pub(crate) fn check(&self) -> Result<(), String> {
        if self.cancelled() {
            Err("AI indexing generation cancelled".into())
        } else {
            Ok(())
        }
    }
    pub(crate) fn inference_checkpoint(&self) -> Result<(), String> {
        crate::ai_work_gate::playback_checkpoint(|| self.cancelled());
        self.check()
    }
    /// Only the final commit belongs here, never inference or source hashing.
    /// Contention abandons this prepared publication instead of waiting after verification.
    pub(crate) fn commit<T>(
        &self,
        publish: impl FnOnce() -> Result<T, String>,
    ) -> Result<Option<T>, String> {
        let control = match self.state.0.try_lock() {
            Ok(control) => control,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(None),
            Err(std::sync::TryLockError::Poisoned(error)) => return Err(error.to_string()),
        };
        if control.generation != self.generation {
            return Ok(None);
        }
        let result = publish();
        drop(control);
        result.map(Some)
    }
}

#[cfg(test)]
pub(crate) fn test_generation_fence() -> (GenerationFence, impl Fn() + Send + Sync + Clone) {
    let state = AiIndexState::default();
    let fence = GenerationFence::new(&state, 0);
    (fence, move || {
        state.0.lock().unwrap().generation += 1;
    })
}

#[cfg(test)]
#[path = "ai_generation_fence_tests.rs"]
mod fence_tests;
#[cfg(test)]
#[path = "ai_scale_tests.rs"]
mod scale_tests;
fn db() -> Result<Connection, String> {
    let path = crate::index::database_path()?.with_file_name("ai-work.sqlite");
    let db = Connection::open(path).map_err(|e| e.to_string())?;
    db.busy_timeout(Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    initialize(&db)?;
    Ok(db)
}
/// The index and the query must use the same expression to match.
const SERVICE_ORDER: &str = "(CASE service WHEN 'semantic' THEN 0 WHEN 'ocr' THEN 1 ELSE 2 END)";
fn initialize(db: &Connection) -> Result<(), String> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS jobs(workspace TEXT,root TEXT,path TEXT,modified INTEGER,bytes INTEGER,service TEXT,model TEXT,status TEXT NOT NULL DEFAULT 'pending',error TEXT,attempted INTEGER,PRIMARY KEY(workspace,root,path,service));
      CREATE TABLE IF NOT EXISTS exclusions(workspace TEXT,folder TEXT,PRIMARY KEY(workspace,folder));
      CREATE INDEX IF NOT EXISTS idx_ai_pending ON jobs(workspace,status,service);").map_err(|e|e.to_string())?;
    // Without this, every photo sorts the whole remaining queue to find the next one.
    db.execute_batch(&format!("CREATE INDEX IF NOT EXISTS idx_ai_next ON jobs(workspace,{SERVICE_ORDER},root,path) WHERE status='pending';")).map_err(|e| e.to_string())?;
    let columns = db
        .prepare("PRAGMA table_info(jobs)")
        .map_err(|e| e.to_string())?
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    if !columns.iter().any(|name| name == "source_version") {
        db.execute(
            "ALTER TABLE jobs ADD COLUMN source_version TEXT NOT NULL DEFAULT ''",
            [],
        )
        .map_err(|e| e.to_string())?;
        db.execute(
            "UPDATE jobs SET status='pending' WHERE source_version='' AND status='indexed'",
            [],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}
pub(crate) fn normalized(path: &str) -> String {
    path.replace('\\', "/")
        .trim_start_matches("//?/")
        .trim_end_matches('/')
        .to_lowercase()
}
fn within(path: &str, parent: &str) -> bool {
    let path = normalized(path);
    let parent = normalized(parent);
    path == parent || path.starts_with(&(parent + "/"))
}
pub(crate) fn exclusions(workspace: &str) -> Result<Vec<String>, String> {
    exclusions_from(&db()?, workspace)
}
fn exclusions_from(db: &Connection, workspace: &str) -> Result<Vec<String>, String> {
    let mut stmt = db
        .prepare("SELECT folder FROM exclusions WHERE workspace=?1")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([workspace], |r| r.get(0))
        .map_err(|e| e.to_string())?
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string());
    rows
}
/// As `allowed`, for folders that are already normalized.
fn allowed_normalized(path: &str, excluded: &[String]) -> bool {
    if excluded.is_empty() {
        return true;
    }
    let path = normalized(path);
    !excluded.iter().any(|folder| {
        path.strip_prefix(folder.as_str())
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    })
}
pub(crate) fn allowed(path: &str, excluded: &[String]) -> bool {
    !excluded.iter().any(|folder| within(path, folder))
}

mod manual_policy;
pub(crate) use manual_policy::{
    allows_source, manual_policy_guard, people_scope, ManualBatchPolicy, ManualImage,
    ManualPublication,
};
pub(crate) fn verify_source(
    root: &str,
    path: &str,
    modified: i64,
    bytes: u64,
) -> Result<(), String> {
    let file = crate::safe_media_path(root, path)?;
    let meta = file.metadata().map_err(|e| e.to_string())?;
    let current = meta
        .modified()
        .map_err(|e| e.to_string())?
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs() as i64;
    if meta.len() != bytes || current != modified {
        return Err("The source changed; Sync the library before retrying".into());
    }
    Ok(())
}
/// Legacy manual commands cannot bypass workspace policy or the AI switch.
pub(crate) fn require_allowed(root: &str, paths: &[String]) -> Result<(), String> {
    if crate::user_data::setting("openphoto.ai.optin")?.as_deref() != Some("true") {
        return Err("Turn local AI on before indexing".into());
    }
    let workspace =
        crate::user_data::setting("openphoto.activeWorkspace")?.ok_or("Choose a workspace")?;
    let roots = crate::user_data::workspace_roots(&workspace)?;
    let excluded = exclusions(&workspace)?;
    if !roots.iter().any(|r| normalized(r) == normalized(root)) {
        return Err("This folder is not in the active workspace".into());
    }
    for path in paths {
        let canonical = crate::safe_media_path(root, path)?;
        if !allowed(path, &excluded) || !allowed(&canonical.to_string_lossy(), &excluded) {
            return Err("This folder is excluded from AI indexing".into());
        }
    }
    Ok(())
}
pub(crate) fn active_exclusions() -> Result<Vec<String>, String> {
    match crate::user_data::setting("openphoto.activeWorkspace")? {
        Some(workspace) => exclusions(&workspace),
        None => Ok(vec![]),
    }
}
fn supported(path: &str) -> bool {
    if crate::video_semantic::is_video(path) {
        return true;
    }
    matches!(
        path.rsplit('.')
            .next()
            .unwrap_or("")
            .to_lowercase()
            .as_str(),
        "jpg" | "jpeg" | "png" | "webp" | "gif" | "tif" | "tiff" | "bmp" | "avif"
    )
}
fn model(service: &str) -> String {
    use crate::ai_models::*;
    match service {
        "video" => crate::video_semantic::key(),
        "semantic" => crate::ai_gemma::key(),
        "ocr" => format!("{SUPPORTED_OCR_DETECTOR_SHA256}:{}", ocr_recognizer_key()),
        _ => format!(
            "{}:{SUPPORTED_SFACE_SHA256}",
            crate::ai_models::face_detector_key()
        ),
    }
}
/// Compare rows by a 128-bit fingerprint instead of keeping every path twice.
#[derive(Default)]
struct Fingerprint(std::hash::RandomState, std::hash::RandomState);
impl Fingerprint {
    fn of(&self, value: impl std::hash::Hash) -> (u64, u64) {
        use std::hash::BuildHasher;
        (self.0.hash_one(&value), self.1.hash_one(&value))
    }
}
/// Bring the queue in line with the saved library. Most calls find nothing to
/// do, so unchanged rows are only read, once and in storage order.
fn reconcile(
    db: &mut Connection,
    workspace: &str,
    media: &[Media],
    excluded: &[String],
) -> Result<(), String> {
    // Up to 64 MiB while this runs. The default suits single jobs.
    db.pragma_update(None, "cache_size", -65_536)
        .map_err(|e| e.to_string())?;
    let tx = db.transaction().map_err(|e| e.to_string())?;
    let images = ["semantic", "ocr", "people"].map(|service| (service, model(service)));
    let videos = [("video", model("video"))];
    let services = |path: &str| {
        if crate::video_semantic::is_video(path) {
            &videos[..]
        } else {
            &images[..]
        }
    };
    let excluded: Vec<String> = excluded.iter().map(|folder| normalized(folder)).collect();
    let wanted: Vec<&Media> = media
        .iter()
        .filter(|item| supported(&item.1) && allowed_normalized(&item.1, &excluded))
        .collect();
    let fingerprint = Fingerprint::default();
    let paths: HashSet<_> = wanted
        .iter()
        .map(|(root, path, ..)| fingerprint.of((root.as_str(), path.as_str())))
        .collect();
    let mut current = HashSet::with_capacity(wanted.len() * 3);
    let mut removed: Vec<i64> = Vec::new();
    {
        let mut statement = tx.prepare("SELECT rowid,root,path,modified,bytes,service,model,source_version FROM jobs WHERE +workspace=?1").map_err(|e| e.to_string())?;
        let mut rows = statement.query([workspace]).map_err(|e| e.to_string())?;
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            let text = |index| -> Result<&str, String> {
                row.get_ref(index)
                    .and_then(|value| value.as_str().map_err(Into::into))
                    .map_err(|e| e.to_string())
            };
            let number = |index| row.get::<_, i64>(index).map_err(|e| e.to_string());
            let (root, path) = (text(1)?, text(2)?);
            if paths.contains(&fingerprint.of((root, path))) {
                current.insert(fingerprint.of((
                    (root, path, number(3)?, number(4)?),
                    (text(5)?, text(6)?, text(7)?),
                )));
            } else {
                removed.push(number(0)?);
            }
        }
    }
    {
        let mut queue = tx.prepare("INSERT INTO jobs(workspace,root,path,modified,bytes,service,model,status,source_version) VALUES(?1,?2,?3,?4,?5,?6,?7,'pending',?8) ON CONFLICT(workspace,root,path,service) DO UPDATE SET modified=excluded.modified,bytes=excluded.bytes,model=excluded.model,source_version=excluded.source_version,status='pending',error=NULL WHERE jobs.modified!=excluded.modified OR jobs.bytes!=excluded.bytes OR jobs.model!=excluded.model OR jobs.source_version!=excluded.source_version").map_err(|e|e.to_string())?;
        for (root, path, modified, bytes, version) in wanted {
            for (service, model) in services(path) {
                let known = fingerprint.of((
                    (root.as_str(), path.as_str(), *modified, *bytes as i64),
                    (*service, model.as_str(), version.as_str()),
                ));
                if !current.contains(&known) {
                    queue
                        .execute(params![
                            workspace, root, path, modified, bytes, service, model, version
                        ])
                        .map_err(|e| e.to_string())?;
                }
            }
        }
        // Removing/excluding a folder removes queue ownership, never source media or shared indexes.
        let mut remove = tx
            .prepare("DELETE FROM jobs WHERE rowid=?1")
            .map_err(|e| e.to_string())?;
        for row in removed {
            remove.execute([row]).map_err(|e| e.to_string())?;
        }
    }
    tx.execute(
        "UPDATE jobs SET status='pending' WHERE workspace=?1 AND status IN ('running','blocked')",
        [workspace],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())
}
fn media(workspace: &str) -> Result<Vec<Media>, String> {
    let mut all = vec![];
    let mut roots = crate::user_data::workspace_roots(workspace)?;
    roots.sort_by_key(|r| std::cmp::Reverse(r.len()));
    let mut seen = HashSet::new();
    for root in roots {
        let scan = crate::index::saved_library(root.clone())?;
        if scan.truncated {
            return Err(
                "This library exceeds the current saved-index limit; indexing is paused".into(),
            );
        }
        for photo in scan.photos {
            if !seen.insert(normalized(&photo.path)) {
                continue;
            }
            all.push((
                root.clone(),
                photo.path,
                photo.modified_unix as i64,
                photo.bytes,
                photo.source_version.unwrap_or_default(),
            ));
        }
    }
    Ok(all)
}
#[derive(Clone)]
struct Job {
    root: String,
    path: String,
    modified: i64,
    bytes: u64,
    service: String,
    model: String,
    source_version: String,
}
fn next(db: &Connection, workspace: &str) -> Result<Option<Job>, String> {
    use rusqlite::OptionalExtension;
    db.query_row(&format!("SELECT root,path,modified,bytes,service,model,source_version FROM jobs WHERE workspace=?1 AND status='pending' ORDER BY {SERVICE_ORDER},root,path LIMIT 1"),[workspace],|r|Ok(Job{root:r.get(0)?,path:r.get(1)?,modified:r.get(2)?,bytes:r.get(3)?,service:r.get(4)?,model:r.get(5)?,source_version:r.get(6)?})).optional().map_err(|e|e.to_string())
}
enum Worker {
    Semantic(Box<crate::ai_embeddings::IndexWorker>),
    Ocr(crate::ai_ocr::IndexWorker),
    People(crate::ai_faces::IndexWorker),
    Video(Box<crate::video_semantic::IndexWorker>),
}
/// Release the previous service before allocating its replacement. On failure,
/// leave the slot empty; a stale worker must never stand in for the new service.
fn replace_worker<T>(
    worker: &mut Option<T>,
    load: impl FnOnce() -> Result<T, String>,
) -> Result<(), String> {
    drop(worker.take());
    *worker = Some(load()?);
    Ok(())
}

#[cfg(test)]
#[path = "ai_worker_lifetime_tests.rs"]
mod worker_lifetime_tests;

impl Worker {
    fn new(
        service: &str,
        device: &str,
        engine: Option<std::path::PathBuf>,
        fence: &GenerationFence,
    ) -> Result<Self, String> {
        match service {
            "video" => Ok(Self::Video(Box::new(
                crate::video_semantic::IndexWorker::new(
                    device,
                    engine.ok_or("Video engine unavailable")?,
                    fence,
                )?,
            ))),
            "semantic" => Ok(Self::Semantic(Box::new(
                crate::ai_embeddings::IndexWorker::new(device, fence)?,
            ))),
            "ocr" => Ok(Self::Ocr(crate::ai_ocr::IndexWorker::new(device, fence)?)),
            _ => Ok(Self::People(crate::ai_faces::IndexWorker::new(
                device, fence,
            )?)),
        }
    }
    fn process(&mut self, j: &Job, fence: &GenerationFence) -> Result<bool, String> {
        if fence.cancelled() {
            return Ok(false);
        }
        if j.source_version.is_empty() {
            return Err("Sync the library to upgrade source identities before indexing".into());
        }
        crate::source_version::verify(&j.root, &j.path, &j.source_version)?;
        let result = match self {
            Self::Semantic(w) => w.process(&j.root, &j.path, j.modified, j.bytes, fence),
            Self::Ocr(w) => w.process(&j.root, &j.path, j.modified, j.bytes, fence),
            Self::People(w) => w.process(&j.root, &j.path, j.modified, j.bytes, fence),
            Self::Video(w) => w.process(&j.root, &j.path, j.modified, j.bytes, fence),
        };
        if fence.cancelled() {
            return Ok(false);
        }
        crate::source_version::verify(&j.root, &j.path, &j.source_version)?;
        result
    }
}
fn finish(
    db: &Connection,
    control: &mut Control,
    generation: u64,
    workspace: &str,
    job: &Job,
    result: Result<bool, String>,
) -> Result<(), String> {
    if control.generation != generation {
        return Ok(());
    }
    let complete = matches!(result, Ok(true));
    let error = result
        .err()
        .map(|e| e.chars().take(1000).collect::<String>());
    let changed=db.execute("UPDATE jobs SET status=?1,error=?2,attempted=unixepoch() WHERE workspace=?3 AND root=?4 AND path=?5 AND service=?6 AND modified=?7 AND bytes=?8 AND model=?9 AND source_version=?10",params![if error.is_some(){"failed"}else if complete{"indexed"}else{"pending"},error,workspace,job.root,job.path,job.service,job.modified,job.bytes,job.model,job.source_version]).map_err(|e|e.to_string())?;
    if changed > 0 && (complete || error.is_some()) {
        control.revision += 1;
    }
    Ok(())
}
fn run(state: AiIndexState) {
    // Declared first so model destruction precedes residency release on exit.
    let mut residency = None;
    let mut worker: Option<Worker> = None;
    let mut service = String::new();
    let mut seen = u64::MAX;
    // Work on the current item. A video takes several steps.
    let mut spent = Duration::ZERO;
    loop {
        let (config, generation) = {
            let mut control = state.0.lock().unwrap();
            match control.config.clone() {
                Some(c) if c.enabled => (c, control.generation),
                _ => {
                    control.running = false;
                    break;
                }
            }
        };
        let step = (|| -> Result<bool, String> {
            let mut database = db()?;
            if seen != generation {
                worker = None;
                residency = None;
                service.clear();
                reconcile(
                    &mut database,
                    &config.workspace,
                    &media(&config.workspace)?,
                    &exclusions(&config.workspace)?,
                )?;
                seen = generation;
            }
            let Some(job) = next(&database, &config.workspace)? else {
                return Ok(false);
            };
            if !std::fs::metadata(&job.root).is_ok_and(|m| m.is_dir()) {
                let mut control = state.0.lock().unwrap();
                if control.generation != generation {
                    return Ok(true);
                }
                database.execute("UPDATE jobs SET status='blocked',error='Folder unavailable. Reconnect it and choose Retry failed / resume.' WHERE workspace=?1 AND root=?2 AND status='pending'",params![config.workspace,job.root]).map_err(|e|e.to_string())?;
                control.revision += 1;
                return Ok(true);
            }
            if residency.is_none() {
                residency = crate::ai_work_gate::retained(|| {
                    state.0.lock().map_or(true, |c| c.generation != generation)
                });
                if residency.is_none() {
                    return Ok(true);
                }
            }
            let Some(_permit) = crate::ai_work_gate::background(|| {
                state.0.lock().map_or(true, |c| c.generation != generation)
            }) else {
                return Ok(true);
            };
            if state.0.lock().unwrap().generation != generation {
                return Ok(true);
            }
            let fence = GenerationFence::new(&state, generation);
            if service != job.service {
                replace_worker(&mut worker, || {
                    Worker::new(&job.service, &config.device, config.engine.clone(), &fence)
                })?;
                service = job.service.clone();
                spent = Duration::ZERO;
            }
            if fence.commit(||database.execute("UPDATE jobs SET status='running' WHERE workspace=?1 AND root=?2 AND path=?3 AND service=?4",params![config.workspace,job.root,job.path,job.service]).map_err(|e|e.to_string()))?.is_none() {
                return Ok(true);
            }
            let begun = Instant::now();
            let result = worker.as_mut().unwrap().process(&job, &fence);
            spent += begun.elapsed();
            let complete = matches!(result, Ok(true));
            let ended = complete || result.is_err();
            // A source unit can finish after pause/exclusion; only its current generation may commit progress.
            let mut control = state.0.lock().unwrap();
            finish(
                &database,
                &mut control,
                generation,
                &config.workspace,
                &job,
                result,
            )?;
            if complete && control.generation == generation {
                control.record_pace(&job.service, spent);
            }
            if ended {
                spent = Duration::ZERO;
            }
            Ok(true)
        })();
        match step {
            Ok(true) => std::thread::sleep(Duration::from_millis(10)),
            result => {
                let mut control = state.0.lock().unwrap();
                if control.generation != generation {
                    continue;
                }
                control.error = result.err();
                control.running = false;
                break;
            }
        }
    }
}

#[tauri::command]
pub fn pause_ai_index(state: tauri::State<'_, AiIndexState>) -> Result<(), String> {
    let mut control = state.0.lock().map_err(|e| e.to_string())?;
    control.generation += 1;
    if let Some(config) = &mut control.config {
        config.enabled = false;
    }
    Ok(())
}
#[tauri::command]
pub fn configure_ai_index(
    app: tauri::AppHandle,
    state: tauri::State<'_, AiIndexState>,
    workspace_id: String,
    enabled: bool,
    device: String,
) -> Result<(), String> {
    crate::ai_runtime::normalized_device(Some(&device))?;
    if !workspace_id.is_empty() {
        crate::user_data::workspace_roots(&workspace_id)?;
    }
    let mut control = state.0.lock().map_err(|e| e.to_string())?;
    control.config = Some(Config {
        workspace: workspace_id.clone(),
        enabled: enabled && !workspace_id.is_empty(),
        device,
        engine: crate::video_engine::directory(&app).ok(),
    });
    control.generation += 1;
    control.error = None;
    control.snapshot = None;
    if enabled && !workspace_id.is_empty() && !control.running {
        control.running = true;
        let copy = state.inner().clone();
        tauri::async_runtime::spawn_blocking(move || run(copy));
    }
    Ok(())
}
#[derive(Serialize, Default)]
pub struct Counts {
    indexed: usize,
    pending: usize,
    failed: usize,
    partial: usize,
    unsupported: usize,
    excluded: usize,
}
#[derive(Serialize)]
pub struct Folder {
    path: String,
    excluded: bool,
    inherited: bool,
    note: Option<String>,
    counts: Counts,
}
#[derive(Serialize)]
pub struct Failure {
    root: String,
    path: String,
    service: String,
    error: String,
    attempted: Option<i64>,
}
/// Queue totals for one kind of recognition.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct ServiceProgress {
    service: String,
    pending: usize,
    indexed: usize,
    failed: usize,
    blocked: usize,
    /// Unknown until an item finishes in this app run.
    milliseconds_per_item: Option<f64>,
}
#[derive(Serialize)]
pub struct Report {
    progress: Vec<ServiceProgress>,
    /// Time left for the services measured so far. Excludes model loading and
    /// waiting for playback or other foreground work.
    eta_seconds: Option<u64>,
    /// False while a service with pending work has not been measured.
    eta_complete: bool,
    media_active: bool,
    counts: Counts,
    folders: Vec<Folder>,
    failures: Vec<Failure>,
    failure_total: usize,
    running: bool,
    error: Option<String>,
    revision: u64,
    generation: u64,
}
fn states(db: &Connection, workspace: &str) -> Result<States, String> {
    // Group in memory. Sorting every path in SQLite takes far longer.
    let mut statement = db
        .prepare(
            "SELECT root,path,modified,bytes,status,source_version FROM jobs WHERE +workspace=?1",
        )
        .map_err(|e| e.to_string())?;
    let mut states = States::new();
    let rows = statement
        .query_map([workspace], |r| {
            let status = r.get_ref(4)?.as_str()?;
            Ok((
                (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(5)?),
                status == "indexed",
                status == "failed",
            ))
        })
        .map_err(|e| e.to_string())?;
    for row in rows {
        let (source, indexed, failed) = row.map_err(|e| e.to_string())?;
        let state = states.entry(source).or_default();
        state.0 += usize::from(indexed);
        state.1 |= failed;
    }
    Ok(states)
}
fn service_progress(
    db: &Connection,
    workspace: &str,
    pace: &HashMap<String, f64>,
) -> Result<(Vec<ServiceProgress>, Option<u64>, bool), String> {
    let mut statement = db.prepare("SELECT service,status,COUNT(*) FROM jobs WHERE workspace=?1 GROUP BY status,service ORDER BY service").map_err(|e|e.to_string())?;
    let rows = statement
        .query_map([workspace], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, usize>(2)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut services = std::collections::BTreeMap::<String, ServiceProgress>::new();
    for row in rows {
        let (service, status, count) = row.map_err(|e| e.to_string())?;
        let entry = services.entry(service).or_default();
        *match status.as_str() {
            "indexed" => &mut entry.indexed,
            "failed" => &mut entry.failed,
            "blocked" => &mut entry.blocked,
            _ => &mut entry.pending,
        } += count;
    }
    let mut left = None;
    let mut complete = true;
    let services = services
        .into_iter()
        .map(|(service, mut entry)| {
            entry.milliseconds_per_item = pace.get(&service).copied();
            if entry.pending > 0 {
                match entry.milliseconds_per_item {
                    Some(each) => *left.get_or_insert(0.0) += each * entry.pending as f64,
                    None => complete = false,
                }
            }
            entry.service = service;
            entry
        })
        .collect();
    Ok((
        services,
        left.map(|milliseconds: f64| (milliseconds / 1000.0).ceil() as u64),
        complete,
    ))
}
// Classify each source once. Nested roots may refer to the same file. Keep
// first-match semantics globally and independently for each folder.
fn report_counts<'a>(
    states: &States,
    files: &'a [Media],
    excluded: &[String],
) -> (Counts, HashMap<&'a str, Counts>) {
    let mut total = Counts::default();
    let mut folders = HashMap::<&str, Counts>::new();
    let mut first = HashMap::<String, &str>::with_capacity(files.len());
    let mut overlaps = HashSet::new();
    let excluded: Vec<_> = excluded.iter().map(|p| normalized(p)).collect();
    for file in files {
        let root = file.0.as_str();
        let path = normalized(&file.1);
        let hidden = excluded.iter().any(|parent| {
            path == *parent
                || path
                    .strip_prefix(parent)
                    .is_some_and(|rest| rest.starts_with('/'))
        });
        let count_total = match first.entry(path) {
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(root);
                true
            }
            std::collections::hash_map::Entry::Occupied(entry) => {
                if *entry.get() == root || !overlaps.insert((root, entry.key().clone())) {
                    continue;
                }
                false
            }
        };
        let supported = supported(&file.1);
        let required = if crate::video_semantic::is_video(&file.1) {
            1
        } else {
            3
        };
        let (done, failed) = states.get(file).copied().unwrap_or_default();
        let record = |counts: &mut Counts| {
            if hidden {
                counts.excluded += 1;
                return;
            }
            if !supported {
                counts.unsupported += 1;
                return;
            }
            if failed {
                counts.failed += 1;
            } else if done == required {
                counts.indexed += 1;
            } else {
                counts.pending += 1;
            }
            if done > 0 && done < required {
                counts.partial += 1;
            }
        };
        record(folders.entry(root).or_default());
        if count_total {
            record(&mut total);
        }
    }
    (total, folders)
}

#[cfg(test)]
fn counts(states: &States, files: &[Media], excluded: &[String]) -> Counts {
    report_counts(states, files, excluded).0
}

#[test]
fn report_groups_overlapping_roots_and_versions_without_double_counting() {
    let media = |root: &str, path: &str| (root.to_owned(), path.to_owned(), 1, 2, "v1".to_owned());
    let first = media("C:/", "C:/Albums/One.jpg");
    let nested = media("C:/Albums", "C:/Albums/ONE.JPG");
    let files = vec![
        first.clone(),
        nested.clone(),
        nested.clone(),
        first.clone(),
        media("C:/Albums", "C:/Albums/Two.jpg"),
        media("C:/Albums", "C:/Albums/Trip.mp4"),
    ];
    let states = HashMap::from([
        (first, (3, false)),
        (nested, (1, true)),
        (files[5].clone(), (1, false)),
    ]);
    let (all, folders) = report_counts(&states, &files, &["c:/albums/two.jpg".into()]);
    assert_eq!(
        (all.indexed, all.excluded, all.partial, all.failed),
        (2, 1, 0, 0)
    );
    let child = &folders["C:/Albums"];
    assert_eq!(
        (child.indexed, child.partial, child.failed, child.excluded),
        (1, 1, 1, 1)
    );
    assert_eq!(folders["C:/"].indexed, 1);
}

#[test]
#[ignore = "generated large-library report workload"]
fn report_fifty_thousand_sources() {
    let files: Vec<Media> = (0..50000)
        .map(|i| {
            let root = format!("C:/Album-{}", i % 100);
            let path = format!("{root}/photo-{i}.jpg");
            (root, path, 1, 1000, "v1".into())
        })
        .collect();
    let states = files
        .iter()
        .take(25000)
        .map(|item| (item.clone(), (3, false)))
        .collect();
    let now = std::time::Instant::now();
    let (all, folders) = report_counts(&states, &files, &[]);
    assert_eq!(
        (all.indexed, all.pending, folders.len()),
        (25000, 25000, 100)
    );
    assert!(folders
        .values()
        .all(|folder| folder.indexed == 250 && folder.pending == 250));
    println!(
        "50,000 saved items, 100 roots, counts only {:?}",
        now.elapsed()
    );
}
// A long encode can span several polls. Compare the live worker state before
// enumerating saved media, aggregating rows or touching either database.
#[derive(serde::Deserialize)]
pub struct KnownReport {
    generation: u64,
    revision: u64,
}

impl KnownReport {
    fn current(&self, control: &Control, workspace: &str) -> bool {
        control.running
            && control.generation == self.generation
            && (control.revision == self.revision || control.report_is_recent())
            && control
                .config
                .as_ref()
                .is_some_and(|c| c.enabled && c.workspace == workspace)
    }
}

impl Control {
    /// Counting a very large library takes seconds. While work continues, spend
    /// at most about a tenth of the time on it. Small libraries never notice.
    fn report_is_recent(&self) -> bool {
        self.reported
            .is_some_and(|(at, cost)| at.elapsed() < cost * 10)
    }
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum ReportUpdate {
    Full(Box<Report>),
    Unchanged { unchanged: bool, media_active: bool },
}

#[test]
fn only_the_same_active_worker_can_skip_a_full_report() {
    let mut c = Control {
        config: Some(Config {
            workspace: "one".into(),
            enabled: true,
            device: "cpu".into(),
            engine: None,
        }),
        running: true,
        generation: 2,
        revision: 5,
        ..Default::default()
    };
    let known = KnownReport {
        generation: 2,
        revision: 5,
    };
    assert!(known.current(&c, "one"));
    assert!(!known.current(&c, "two"));
    c.generation += 1;
    assert!(!known.current(&c, "one"));
    c.generation -= 1;
    c.revision += 1;
    assert!(!known.current(&c, "one"));
    c.reported = Some((Instant::now(), Duration::from_secs(60)));
    assert!(
        known.current(&c, "one"),
        "an expensive report is not repeated at once"
    );
    c.reported = Some((Instant::now(), Duration::ZERO));
    assert!(!known.current(&c, "one"));
    c.revision -= 1;
    c.running = false;
    assert!(!known.current(&c, "one"));
    c.running = true;
    c.config.as_mut().unwrap().enabled = false;
    assert!(!known.current(&c, "one"));
}

#[tauri::command]
pub async fn ai_index_report(
    state: tauri::State<'_, AiIndexState>,
    workspace_id: String,
    failure_query: Option<String>,
    failure_offset: Option<usize>,
    known: Option<KnownReport>,
) -> Result<ReportUpdate, String> {
    let passive = failure_query.is_none() && failure_offset.is_none();
    let query = failure_query.unwrap_or_default();
    if query.chars().count() > 500 {
        return Err("Keep failure searches within 500 characters".into());
    }
    let offset = failure_offset.unwrap_or(0).min(1_000_000);
    let copy = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move||{
    let begun=Instant::now();
    let (cached,generation,revision,pace)={
        let c=copy.0.lock().map_err(|e|e.to_string())?;
        if passive && known.is_some_and(|last|last.current(&c, &workspace_id)) {
            return Ok(ReportUpdate::Unchanged{unchanged:true,media_active:crate::ai_work_gate::media_active()});
        }
        (c.snapshot.as_ref().filter(|(w,_)|w==&workspace_id).map(|(_,f)|f.clone()),c.generation,c.revision,c.pace.clone())
    };
    let files=match cached {Some(files)=>files,None=>{let files=Arc::new(media(&workspace_id)?);let mut c=copy.0.lock().map_err(|e|e.to_string())?;if c.generation==generation{c.snapshot=Some((workspace_id.clone(),files.clone()));}files}};
    let excluded=exclusions(&workspace_id)?;let database=db()?;let states=states(&database,&workspace_id)?;let mut folders=vec![];
    let roots=crate::user_data::workspace_roots(&workspace_id)?;
    let (counts, mut per_root)=report_counts(&states,&files,&excluded);
    let (progress,eta_seconds,eta_complete)=service_progress(&database,&workspace_id,&pace)?;
    for root in &roots {let note=database.query_row("SELECT error FROM jobs WHERE workspace=?1 AND root=?2 AND status='blocked' LIMIT 1",params![workspace_id,root],|r|r.get::<_,String>(0)).optional().map_err(|e|e.to_string())?;folders.push(Folder{note,excluded:!allowed(root,&excluded),inherited:!allowed(root,&excluded)&&!excluded.iter().any(|folder|normalized(folder)==normalized(root)),counts:per_root.remove(root.as_str()).unwrap_or_default(),path:root.clone()});}
    crate::search_providers::attach_current(&database,&crate::index::database_path()?)?;
    crate::search_providers::prepare_scope(&database,&excluded)?;
    let (failures, failure_total) = failure_page(&database, &workspace_id, &roots, &query, offset)?;
    let mut control=copy.0.lock().map_err(|e|e.to_string())?;if control.generation!=generation{return Err("Index state changed; refresh status".into());}
    if passive{control.reported=Some((Instant::now(),begun.elapsed()));}
    let current=control.config.as_ref().is_some_and(|c|c.workspace==workspace_id);
    // Never stamp a snapshot with a revision published after its read began.
    // A racing completion must force the next poll to fetch fresh counts.
    Ok(ReportUpdate::Full(Box::new(Report{progress,eta_seconds,eta_complete,counts,media_active:crate::ai_work_gate::media_active(),folders,failures,failure_total,running:current&&control.running,error:if current{control.error.clone()}else{None},revision,generation})))
 }).await.map_err(|e|e.to_string())?
}

fn failure_page(
    db: &Connection,
    workspace: &str,
    roots: &[String],
    query: &str,
    offset: usize,
) -> Result<(Vec<Failure>, usize), String> {
    let roots_json = serde_json::to_string(roots).map_err(|e| e.to_string())?;
    // The worker records a Sync failure with an empty version for an unverified source.
    let predicate = "FROM jobs j JOIN visible_media m ON m.root=j.root AND m.path=j.path
        AND m.modified_unix=j.modified AND m.bytes=j.bytes AND j.source_version=coalesce(m.source_version,'')
        WHERE j.workspace=?1 AND j.status='failed' AND j.root IN (SELECT value FROM json_each(?2))
        AND instr(lower(j.path||' '||j.service||' '||coalesce(j.error,'')),lower(?3))>0";
    // Pin the same jobs and media snapshots for both pagination queries.
    let tx = db.unchecked_transaction().map_err(|e| e.to_string())?;
    let failures = {
        let mut statement = tx
            .prepare(&format!(
                "SELECT j.root,j.path,j.service,j.error,j.attempted {predicate}
                ORDER BY j.attempted DESC,j.path,j.root,j.service LIMIT 100 OFFSET ?4"
            ))
            .map_err(|e| e.to_string())?;
        let rows = statement
            .query_map(params![workspace, roots_json, query, offset], |row| {
                Ok(Failure {
                    root: row.get(0)?,
                    path: row.get(1)?,
                    service: row.get(2)?,
                    error: row.get(3)?,
                    attempted: row.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };
    let total = tx
        .query_row(
            &format!("SELECT COUNT(*) {predicate}"),
            params![workspace, roots_json, query],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok((failures, total))
}
#[tauri::command]
pub fn ai_index_exclude(
    state: tauri::State<'_, AiIndexState>,
    workspace_id: String,
    folder: String,
    excluded: bool,
) -> Result<(), String> {
    let mut policy = manual_policy_guard()?;
    if !crate::user_data::workspace_roots(&workspace_id)?.contains(&folder) {
        return Err("Choose a registered workspace folder".into());
    }
    if !excluded
        && exclusions(&workspace_id)?
            .iter()
            .any(|parent| within(&folder, parent) && normalized(parent) != normalized(&folder))
    {
        return Err("Enable the parent folder first".into());
    }
    // Fence before the policy changes, so in-flight completion cannot publish current progress.
    let mut control = state.0.lock().map_err(|e| e.to_string())?;
    control.generation += 1;
    let database = db()?;
    let changed = if excluded {
        database.execute(
            "INSERT OR IGNORE INTO exclusions VALUES(?1,?2)",
            params![workspace_id, folder],
        )
    } else {
        database.execute(
            "DELETE FROM exclusions WHERE workspace=?1 AND folder=?2",
            params![workspace_id, folder],
        )
    }
    .map_err(|e| e.to_string())?;
    if changed != 0 {
        *policy = policy.wrapping_add(1);
    }
    drop(policy);
    if control
        .config
        .as_ref()
        .is_some_and(|c| c.workspace == workspace_id && c.enabled)
        && !control.running
    {
        control.running = true;
        control.error = None;
        let copy = state.inner().clone();
        tauri::async_runtime::spawn_blocking(move || run(copy));
    }
    Ok(())
}
#[tauri::command]
pub fn retry_ai_index(
    state: tauri::State<'_, AiIndexState>,
    workspace_id: String,
    path: Option<String>,
) -> Result<(), String> {
    crate::user_data::workspace_roots(&workspace_id)?;
    db()?.execute("UPDATE jobs SET status='pending',error=NULL WHERE workspace=?1 AND status IN ('failed','blocked') AND (?2 IS NULL OR path=?2)",params![workspace_id,path]).map_err(|e|e.to_string())?;
    let mut control = state.0.lock().map_err(|e| e.to_string())?;
    control.generation += 1;
    control.error = None;
    if control
        .config
        .as_ref()
        .is_some_and(|c| c.workspace == workspace_id && c.enabled)
        && !control.running
    {
        control.running = true;
        let copy = state.inner().clone();
        tauri::async_runtime::spawn_blocking(move || run(copy));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn memory() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        initialize(&db).unwrap();
        db
    }
    #[test]
    fn failure_page_matches_current_source_versions_and_keeps_total_on_empty_pages() {
        let db = memory();
        db.execute_batch(
            "CREATE TEMP TABLE visible_media(root TEXT,path TEXT,modified_unix INTEGER,bytes INTEGER,source_version TEXT);
             INSERT INTO visible_media VALUES
                ('r','current',10,42,'v2'),('r','stale',10,42,'v2'),
                ('r','legacy',10,42,'v2'),('r','unknown',10,42,NULL);
             INSERT INTO jobs(workspace,root,path,modified,bytes,service,model,status,error,attempted,source_version)
             VALUES
                ('w','r','current',10,42,'ocr','m','failed','Decode error',1,'v2'),
                ('w','r','stale',10,42,'ocr','m','failed','Decode error',4,'v1'),
                ('w','r','legacy',10,42,'ocr','m','failed','Decode error',3,''),
                ('w','r','unknown',10,42,'ocr','m','failed','Sync required',2,'');",
        )
        .unwrap();
        let roots = ["r".to_string()];
        let (page, total) = failure_page(&db, "w", &roots, "", 0).unwrap();
        assert_eq!(total, 2);
        assert_eq!(
            page.iter().map(|row| row.path.as_str()).collect::<Vec<_>>(),
            ["unknown", "current"]
        );
        let (page, total) = failure_page(&db, "w", &roots, "DECODE", 0).unwrap();
        assert_eq!(total, 1);
        assert_eq!(page[0].path, "current");
        let (page, total) = failure_page(&db, "w", &roots, "DECODE", 100).unwrap();
        assert!(page.is_empty());
        assert_eq!(total, 1);
    }

    fn files() -> Vec<Media> {
        vec![
            (
                "C:/photos".into(),
                "C:/photos/one.jpg".into(),
                10,
                42,
                "v1".into(),
            ),
            (
                "C:/photos".into(),
                "C:/photos/private/two.jpg".into(),
                10,
                21,
                "v1".into(),
            ),
            (
                "C:/photos".into(),
                "C:/photos/clip.mp4".into(),
                10,
                80,
                "v1".into(),
            ),
        ]
    }
    #[test]
    fn next_job_comes_from_the_index_in_service_then_path_order() {
        let mut db = memory();
        reconcile(&mut db, "a", &files(), &[]).unwrap();
        let plan: Vec<String> = db
            .prepare(&format!("EXPLAIN QUERY PLAN SELECT path FROM jobs WHERE workspace='a' AND status='pending' ORDER BY {SERVICE_ORDER},root,path LIMIT 1"))
            .unwrap()
            .query_map([], |r| r.get(3))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert!(
            plan.iter().any(|step| step.contains("idx_ai_next")),
            "{plan:?}"
        );
        assert!(
            !plan.iter().any(|step| step.contains("TEMP B-TREE")),
            "{plan:?}"
        );
        let mut order = Vec::new();
        while let Some(job) = next(&db, "a").unwrap() {
            finish(&db, &mut Control::default(), 0, "a", &job, Ok(true)).unwrap();
            order.push((job.service, job.path));
        }
        let expect = [
            ("semantic", "one.jpg"),
            ("semantic", "private/two.jpg"),
            ("ocr", "one.jpg"),
            ("ocr", "private/two.jpg"),
            ("video", "clip.mp4"),
            ("people", "one.jpg"),
            ("people", "private/two.jpg"),
        ]
        .map(|(service, path)| (service.to_owned(), format!("C:/photos/{path}")));
        assert_eq!(order, expect);
    }
    #[test]
    fn progress_reports_each_service_and_a_time_only_for_measured_work() {
        let mut db = memory();
        reconcile(&mut db, "a", &files(), &[]).unwrap();
        reconcile(&mut db, "other", &files(), &[]).unwrap();
        let mut control = Control::default();
        let (services, left, complete) = service_progress(&db, "a", &control.pace).unwrap();
        assert_eq!(services.iter().map(|s| s.pending).sum::<usize>(), 7);
        assert_eq!((left, complete), (None, false));
        control.record_pace("semantic", Duration::from_millis(1000));
        control.record_pace("semantic", Duration::from_millis(2000));
        let job = next(&db, "a").unwrap().unwrap();
        finish(&db, &mut control, 0, "a", &job, Ok(true)).unwrap();
        let (services, left, complete) = service_progress(&db, "a", &control.pace).unwrap();
        let semantic = services.iter().find(|s| s.service == "semantic").unwrap();
        assert_eq!((semantic.indexed, semantic.pending), (1, 1));
        assert!((semantic.milliseconds_per_item.unwrap() - 1100.0).abs() < 0.01);
        assert_eq!((left, complete), (Some(2), false));
        for service in ["ocr", "people", "video"] {
            control.record_pace(service, Duration::from_millis(100));
        }
        let (_, left, complete) = service_progress(&db, "a", &control.pace).unwrap();
        assert_eq!((left, complete), (Some(2), true));
        db.execute("UPDATE jobs SET status='indexed'", []).unwrap();
        assert_eq!(service_progress(&db, "a", &control.pace).unwrap().1, None);
    }
    #[test]
    fn migrating_legacy_queue_success_requires_reindexing() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE jobs(workspace TEXT,root TEXT,path TEXT,modified INTEGER,bytes INTEGER,service TEXT,model TEXT,status TEXT,error TEXT,attempted INTEGER,PRIMARY KEY(workspace,root,path,service)); INSERT INTO jobs VALUES('a','root','photo.jpg',10,42,'semantic','model','indexed',NULL,NULL);").unwrap();
        initialize(&db).unwrap();
        let state: String = db
            .query_row("SELECT status FROM jobs", [], |r| r.get(0))
            .unwrap();
        assert_eq!(state, "pending");
        initialize(&db).unwrap();
        let version: String = db
            .query_row("SELECT source_version FROM jobs", [], |r| r.get(0))
            .unwrap();
        assert!(version.is_empty());
    }

    #[test]
    fn updated_ocr_recognition_only_requeues_previous_ocr_jobs() {
        use crate::ai_models::{SUPPORTED_OCR_DETECTOR_SHA256, SUPPORTED_OCR_RECOGNIZER_SHA256};
        let mut db = memory();
        let items = files();
        reconcile(&mut db, "a", &items, &[]).unwrap();
        db.execute("UPDATE jobs SET status='indexed'", []).unwrap();
        db.execute(
            "UPDATE jobs SET model=CASE WHEN path LIKE '%one.jpg' THEN ?1 ELSE ?2 END WHERE service='ocr'",
            [format!(
                "{}:{SUPPORTED_OCR_DETECTOR_SHA256}:{SUPPORTED_OCR_RECOGNIZER_SHA256}",
                crate::image_decode::POLICY
            ), format!(
                "{SUPPORTED_OCR_DETECTOR_SHA256}:ppocrv4-en-rec-mobile:{}:ctc-v2:crop-v2:width-v1:{SUPPORTED_OCR_RECOGNIZER_SHA256}",
                crate::image_decode::POLICY
            )],
        )
        .unwrap();
        reconcile(&mut db, "a", &items, &[]).unwrap();
        let pending: (i64, i64) = db.query_row(
            "SELECT COUNT(*), COALESCE(SUM(service='ocr' AND model=?1),0) FROM jobs WHERE status='pending'",
            [model("ocr")],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ).unwrap();
        assert_eq!(pending, (2, 2));
    }

    #[test]
    fn weak_box_recovery_requeues_the_old_people_model_only() {
        let mut db = memory();
        let items = files();
        reconcile(&mut db, "a", &items, &[]).unwrap();
        db.execute("UPDATE jobs SET status='indexed'", []).unwrap();
        db.execute(
            "UPDATE jobs SET model=?1 WHERE service='people' AND path LIKE '%one.jpg'",
            [format!(
                "{}:{}:{}",
                crate::image_decode::POLICY,
                crate::ai_models::SUPPORTED_YUNET_SHA256,
                crate::ai_models::SUPPORTED_SFACE_SHA256
            )],
        )
        .unwrap();
        reconcile(&mut db, "a", &items, &[]).unwrap();
        let mut statement = db
            .prepare("SELECT service, path FROM jobs WHERE status='pending'")
            .unwrap();
        let pending = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<Vec<(String, String)>>>()
            .unwrap();
        assert_eq!(pending, [("people".into(), items[0].1.clone())]);
    }

    #[test]
    fn changed_content_with_identical_size_and_seconds_requeues_and_rejects_old_completion() {
        let mut db = memory();
        let mut items = files();
        reconcile(&mut db, "a", &items, &[]).unwrap();
        let old = next(&db, "a").unwrap().unwrap();
        db.execute("UPDATE jobs SET status='indexed'", []).unwrap();
        items[0].4 = "different-content-same-metadata".into();
        reconcile(&mut db, "a", &items, &[]).unwrap();
        let mut control = Control::default();
        finish(&db, &mut control, 0, "a", &old, Ok(true)).unwrap();
        assert_eq!(control.revision, 0);
        assert_eq!(counts(&states(&db, "a").unwrap(), &items, &[]).pending, 1);
        assert_eq!(next(&db, "a").unwrap().unwrap().source_version, items[0].4);
    }

    #[test]
    fn obsolete_generations_and_source_versions_cannot_publish_progress() {
        let mut db = memory();
        let mut items = files();
        reconcile(&mut db, "a", &items, &[]).unwrap();
        let old = next(&db, "a").unwrap().unwrap();
        let mut control = Control {
            generation: 2,
            ..Default::default()
        };
        finish(&db, &mut control, 1, "a", &old, Ok(true)).unwrap();
        assert_eq!(control.revision, 0);
        items[0].2 = 20;
        reconcile(&mut db, "a", &items, &[]).unwrap();
        finish(&db, &mut control, 2, "a", &old, Ok(true)).unwrap();
        assert_eq!(control.revision, 0);
        let current = next(&db, "a").unwrap().unwrap();
        finish(&db, &mut control, 2, "a", &current, Ok(false)).unwrap();
        assert_eq!(control.revision, 0);
        finish(
            &db,
            &mut control,
            2,
            "a",
            &current,
            Err("Decode failed".into()),
        )
        .unwrap();
        assert_eq!(control.revision, 1);
        assert_eq!(counts(&states(&db, "a").unwrap(), &items, &[]).failed, 1);
    }
    #[test]
    fn scope_boundaries_ignore_case_separators_and_verbatim_prefix_without_prefix_collisions() {
        let excluded = vec!["C:\\Photos\\Private".into()];
        assert!(!allowed("\\\\?\\c:\\photos\\PRIVATE\\one.jpg", &excluded));
        assert!(allowed("C:/photos/private-other/one.jpg", &excluded));
        assert!(allowed("D:/photos/private/one.jpg", &excluded));
    }
    #[test]
    fn reconciliation_keeps_current_success_and_failures_and_resets_only_changed_versions() {
        let mut db = memory();
        let mut items = files();
        let excluded = vec!["C:/photos/private".into()];
        reconcile(&mut db, "a", &items, &excluded).unwrap();
        assert_eq!(states(&db, "a").unwrap().len(), 2);
        db.execute(
            "UPDATE jobs SET status='indexed' WHERE service='semantic'",
            [],
        )
        .unwrap();
        db.execute(
            "UPDATE jobs SET status='failed',error='corrupt' WHERE service='ocr'",
            [],
        )
        .unwrap();
        reconcile(&mut db, "a", &items, &excluded).unwrap();
        let c = counts(&states(&db, "a").unwrap(), &items, &excluded);
        assert_eq!(
            (c.failed, c.partial, c.excluded, c.unsupported),
            (1, 1, 1, 0)
        );
        items[0].2 = 11;
        reconcile(&mut db, "a", &items, &excluded).unwrap();
        assert_eq!(
            counts(&states(&db, "a").unwrap(), &items, &excluded).pending,
            2
        );
        db.execute("UPDATE jobs SET status='indexed',model='old-policy'", [])
            .unwrap();
        reconcile(&mut db, "a", &items, &excluded).unwrap();
        assert_eq!(
            counts(&states(&db, "a").unwrap(), &items, &excluded).indexed,
            0
        );
    }
    #[test]
    fn interrupted_jobs_resume_and_exclusion_removes_only_queue_ownership() {
        let mut db = memory();
        let items = files();
        reconcile(&mut db, "a", &items, &[]).unwrap();
        reconcile(&mut db, "b", &items, &[]).unwrap();
        db.execute("UPDATE jobs SET status='running' WHERE workspace='a'", [])
            .unwrap();
        initialize(&db).unwrap();
        reconcile(&mut db, "a", &items, &[]).unwrap();
        assert!(next(&db, "a").unwrap().is_some());
        reconcile(&mut db, "a", &items, &["C:/photos".into()]).unwrap();
        assert!(next(&db, "a").unwrap().is_none());
        assert!(next(&db, "b").unwrap().is_some());
        reconcile(&mut db, "a", &items, &[]).unwrap();
        assert!(next(&db, "a").unwrap().is_some());
    }
    #[test]
    fn counts_are_files_not_service_rows_and_deduplicate_overlapping_sources() {
        let mut db = memory();
        let mut items = files();
        items.push(items[0].clone());
        reconcile(&mut db, "a", &items, &[]).unwrap();
        db.execute("UPDATE jobs SET status='indexed'", []).unwrap();
        let c = counts(&states(&db, "a").unwrap(), &items, &[]);
        assert_eq!((c.indexed, c.pending, c.unsupported), (3, 0, 0));
    }
}
