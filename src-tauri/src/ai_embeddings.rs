//! Persistent local semantic image embeddings.
//! Embeddings are stored in application data and never written to original photos.
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::{path::Path, time::UNIX_EPOCH};

#[derive(Serialize)]
pub struct EmbeddingStatus {
    indexed: usize,
    stale: usize,
    model_sha256: String,
}

pub(crate) fn database() -> Result<Connection, String> {
    let directory = dirs::data_local_dir()
        .ok_or("Windows local data directory unavailable")?
        .join("Open-Photo");
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let connection = Connection::open(directory.join("ai-embeddings-gemma2.sqlite"))
        .map_err(|e| e.to_string())?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    initialize(&connection)?;
    Ok(connection)
}

pub(crate) fn initialize(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS semantic_embeddings (
                root TEXT NOT NULL,
                path TEXT NOT NULL,
                modified_unix INTEGER NOT NULL,
                model_sha256 TEXT NOT NULL,
                dimensions INTEGER NOT NULL,
                vector BLOB NOT NULL,
                PRIMARY KEY(root, path)
            );
            CREATE INDEX IF NOT EXISTS idx_semantic_model ON semantic_embeddings(model_sha256);",
        )
        .map_err(|e| e.to_string())?;
    crate::video_semantic::initialize(connection)?;
    crate::source_version::initialize(connection)
}

fn encode_f32(values: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(values.len() * 4);
    for value in values {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}

fn modified_unix(source: &Path) -> Result<i64, String> {
    source
        .metadata()
        .map_err(|e| e.to_string())?
        .modified()
        .map_err(|e| e.to_string())?
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())
        .map(|duration| duration.as_secs() as i64)
}

pub(crate) fn embedding_is_current(
    db: &Connection,
    root: &str,
    path: &str,
    modified_unix: i64,
    model_key: &str,
    version: &str,
) -> Result<bool, String> {
    if !crate::source_version::matches(db, root, path, version)? {
        return Ok(false);
    }
    db.query_row(
        "SELECT EXISTS(
            SELECT 1 FROM semantic_embeddings
            WHERE root=?1 AND path=?2 AND modified_unix=?3
              AND model_sha256=?4 AND dimensions=512
        )",
        params![root, path, modified_unix, model_key],
        |row| row.get::<_, i64>(0),
    )
    .map(|exists| exists != 0)
    .map_err(|e| e.to_string())
}

/// A vector already made from the same bytes, for photos that were moved, copied
/// or only given a new timestamp. The vector and its version row are always
/// written together, so a match means this model has seen exactly this photo.
pub(crate) fn same_photo_vector(
    db: &Connection,
    model_key: &str,
    version: &str,
) -> Result<Option<Vec<f32>>, String> {
    let Some(content) = crate::source_version::content(version) else {
        return Ok(None);
    };
    db.query_row(
        "SELECT a.vector FROM ai_source_versions v
         JOIN semantic_embeddings a ON a.root=v.root AND a.path=v.path
         WHERE substr(v.version,-64)=?1 AND v.version LIKE 'source-v1:%'
           AND a.model_sha256=?2 AND a.dimensions=512 AND length(a.vector)=2048 LIMIT 1",
        params![content, model_key],
        |row| row.get::<_, Vec<u8>>(0),
    )
    .optional()
    .map_err(|e| e.to_string())?
    .map(|blob| decode_f32(&blob))
    .transpose()
}

#[cfg(test)]
pub(crate) fn store_embedding(
    db: &Connection,
    root: &str,
    path: &str,
    modified_unix: i64,
    model_key: &str,
    values: &[f32],
    version: &str,
) -> Result<usize, String> {
    Embedding {
        root,
        path,
        modified_unix,
        model_key,
        values,
        version,
    }
    .stage(db)?
    .commit()
}
struct Embedding<'a> {
    root: &'a str,
    path: &'a str,
    modified_unix: i64,
    model_key: &'a str,
    values: &'a [f32],
    version: &'a str,
}
struct PreparedEmbedding<'db> {
    transaction: rusqlite::Transaction<'db>,
    dimensions: usize,
}
#[cfg(test)]
#[path = "ai_embedding_publication_tests.rs"]
mod publication_tests;
impl PreparedEmbedding<'_> {
    fn commit(self) -> Result<usize, String> {
        self.transaction.commit().map_err(|e| e.to_string())?;
        Ok(self.dimensions)
    }
    fn commit_if_current(
        self,
        fence: &crate::ai_index::GenerationFence,
    ) -> Result<Option<usize>, String> {
        fence.commit(|| self.commit())
    }
}
impl Embedding<'_> {
    fn stage<'db>(&self, db: &'db Connection) -> Result<PreparedEmbedding<'db>, String> {
        let Self {
            root,
            path,
            modified_unix,
            model_key,
            values,
            version,
        } = *self;
        let transaction = db.unchecked_transaction().map_err(|e| e.to_string())?;
        let db = &transaction;
        let dimensions = values.len();
        let vector = encode_f32(values);
        db.execute(
        "INSERT INTO semantic_embeddings(root,path,modified_unix,model_sha256,dimensions,vector)
         VALUES(?1,?2,?3,?4,?5,?6)
         ON CONFLICT(root,path) DO UPDATE SET
           modified_unix=excluded.modified_unix,
           model_sha256=excluded.model_sha256,
           dimensions=excluded.dimensions,
           vector=excluded.vector",
        params![
            root,
            path,
            modified_unix,
            model_key,
            dimensions as i64,
            vector
        ],
    )
    .map_err(|e| e.to_string())?;
        crate::source_version::publish(db, root, path, version)?;
        Ok(PreparedEmbedding {
            transaction,
            dimensions,
        })
    }
}

#[tauri::command]
pub async fn ai_index_semantic_image(
    root: String,
    path: String,
    device: Option<String>,
) -> Result<usize, String> {
    crate::ai_runtime::normalized_device(device.as_deref())?;
    let queued = crate::ai_index::ManualPublication::queued()?;
    crate::ai_work_gate::direct(move || index_semantic_image_blocking(root, path, device, queued))
        .await
}
fn index_semantic_image_blocking(
    root: String,
    path: String,
    device: Option<String>,
    queued: crate::ai_index::ManualPublication,
) -> Result<usize, String> {
    use crate::ai_index::{ManualBatchPolicy, ManualImage};
    let workspace = ManualBatchPolicy::capture_workspace(&root, std::slice::from_ref(&path))?;
    let policy = ManualBatchPolicy::start(workspace, &root)?;
    let (source, publication) = match policy.image(&root, &path) {
        ManualImage::Allowed(source, publication) => (source, publication),
        ManualImage::Rejected(error) | ManualImage::Stop(error) => return Err(error),
    };
    queued.require_same_scope(&publication)?;
    let version = crate::source_version::capture(&root, &path)?;
    let modified_unix = modified_unix(&source)?;
    let result = crate::ai_inference::run_semantic_image(root.clone(), path.clone(), device)?;
    let db = database()?;
    let prepared = Embedding {
        root: &root,
        path: &path,
        modified_unix,
        model_key: &result.model_key,
        values: &result.values,
        version: &version,
    }
    .stage(&db)?;
    publication.commit(|| prepared.commit())
}

#[derive(Serialize)]
pub struct BatchEmbeddingResult {
    requested: usize,
    cancelled: usize,
    indexed: usize,
    skipped: usize,
    failed: usize,
    errors: Vec<String>,
}

fn index_semantic_batch_blocking(
    root: String,
    paths: Vec<String>,
    device: Option<String>,
    batch: crate::ai_batch::Batch,
    workspace: String,
) -> Result<BatchEmbeddingResult, String> {
    use crate::ai_index::{ManualBatchPolicy, ManualImage};
    let mut result = BatchEmbeddingResult {
        requested: paths.len(),
        cancelled: 0,
        indexed: 0,
        skipped: 0,
        failed: 0,
        errors: Vec::new(),
    };
    let Some((_residency, startup)) = batch.start() else {
        result.cancelled = result.requested;
        return Ok(result);
    };
    let policy = match ManualBatchPolicy::start(workspace, &root) {
        Ok(policy) => policy,
        Err(error) => {
            result.failed = result.requested;
            result.errors.push(error);
            return Ok(result);
        }
    };
    let mut session = crate::ai_inference::semantic_image_session(device.as_deref())?;
    let model_key = session.model_key();
    let db = database()?;
    drop(startup);

    for (index, path) in paths.into_iter().enumerate() {
        let Some(_unit) = batch.unit() else {
            result.cancelled = result.requested - index;
            break;
        };
        let (source, publication) = match policy.image(&root, &path) {
            ManualImage::Allowed(source, publication) => (source, publication),
            ManualImage::Rejected(error) => {
                result.failed += 1;
                result.errors.push(format!("{path}: {error}"));
                continue;
            }
            ManualImage::Stop(error) => {
                result.failed += result.requested - index;
                result.errors.push(error);
                break;
            }
        };
        let modified_unix = match modified_unix(&source) {
            Ok(modified) => modified,
            Err(error) => {
                result.failed += 1;
                result.errors.push(format!("{path}: {error}"));
                continue;
            }
        };
        let version = match crate::source_version::capture(&root, &path) {
            Ok(version) => version,
            Err(error) => {
                result.failed += 1;
                result.errors.push(format!("{path}: {error}"));
                continue;
            }
        };
        match embedding_is_current(&db, &root, &path, modified_unix, &model_key, &version) {
            Ok(true) => {
                result.skipped += 1;
                continue;
            }
            Ok(false) => {}
            Err(error) => {
                result.failed += 1;
                result.errors.push(format!("{path}: {error}"));
                continue;
            }
        }

        match crate::ai_inference::run_semantic_image_with_session(&mut session, &root, &path) {
            Ok(inference) => {
                let write = Embedding {
                    root: &root,
                    path: &path,
                    modified_unix,
                    model_key: &model_key,
                    values: &inference.values,
                    version: &version,
                }
                .stage(&db)
                .and_then(|prepared| {
                    let _committing =
                        crate::ai_index::commit_slot(&root, &path, &version, || false)?;
                    publication.commit(|| prepared.commit())
                });
                if let Err(error) = write {
                    result.failed += 1;
                    result.errors.push(format!("{path}: {error}"));
                } else {
                    result.indexed += 1;
                }
            }
            Err(error) => {
                result.failed += 1;
                result.errors.push(format!("{path}: {error}"));
            }
        }
    }
    Ok(result)
}

#[tauri::command]
pub async fn ai_index_semantic_batch(
    root: String,
    paths: Vec<String>,
    device: Option<String>,
    job_id: Option<String>,
) -> Result<BatchEmbeddingResult, String> {
    crate::ai_runtime::normalized_device(device.as_deref())?;
    let batch = crate::ai_batch::Batch::claim(job_id.as_deref())?;
    let workspace = crate::ai_index::ManualBatchPolicy::capture_workspace(&root, &paths)?;
    if paths.is_empty() || paths.len() > 5000 {
        return Err("Select between 1 and 5,000 photos per AI indexing batch".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        index_semantic_batch_blocking(root, paths, device, batch, workspace)
    })
    .await
    .map_err(|e| format!("AI indexing worker failed: {e}"))?
}

pub(crate) fn decode_f32(bytes: &[u8]) -> Result<Vec<f32>, String> {
    if !bytes.len().is_multiple_of(4) {
        return Err("Stored embedding is corrupt".into());
    }
    Ok(bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|chunk| f32::from_le_bytes(*chunk))
        .collect())
}

/// Compare a stored vector without copying it. Eight running sums let the
/// compiler use vector instructions.
pub(crate) fn cosine_stored(query: &[f32], stored: &[u8]) -> Result<f32, String> {
    let (values, rest) = stored.as_chunks::<4>();
    if values.len() != query.len() || !rest.is_empty() || query.is_empty() {
        return Err("Embedding dimensions do not match".into());
    }
    let (left, left_rest) = query.as_chunks::<8>();
    let (right, right_rest) = values.as_chunks::<8>();
    let mut sums = [[0.0_f32; 8]; 3];
    let mut add = |lane: usize, a: f32, b: f32| {
        sums[0][lane] += a * b;
        sums[1][lane] += a * a;
        sums[2][lane] += b * b;
    };
    for (left, right) in left.iter().zip(right) {
        for lane in 0..8 {
            add(lane, left[lane], f32::from_le_bytes(right[lane]));
        }
    }
    for (lane, (a, b)) in left_rest.iter().zip(right_rest).enumerate() {
        add(lane, *a, f32::from_le_bytes(*b));
    }
    let [dot, left, right] = sums.map(|lanes| lanes.iter().sum::<f32>());
    if left == 0.0 || right == 0.0 {
        return Err("Cannot compare zero-length embedding vectors".into());
    }
    Ok(dot / (left.sqrt() * right.sqrt()))
}

pub(crate) fn cosine_similarity(left: &[f32], right: &[f32]) -> Result<f32, String> {
    if left.len() != right.len() || left.is_empty() {
        return Err("Embedding dimensions do not match".into());
    }
    let mut dot = 0.0_f32;
    let mut left_norm = 0.0_f32;
    let mut right_norm = 0.0_f32;
    for (a, b) in left.iter().zip(right.iter()) {
        dot += a * b;
        left_norm += a * a;
        right_norm += b * b;
    }
    if left_norm == 0.0 || right_norm == 0.0 {
        return Err("Cannot compare zero-length embedding vectors".into());
    }
    Ok(dot / (left_norm.sqrt() * right_norm.sqrt()))
}

#[derive(Serialize)]
pub struct SemanticMatch {
    path: String,
    score: f32,
}

#[tauri::command]
pub async fn ai_find_similar_by_photo(
    root: String,
    path: String,
    limit: usize,
) -> Result<Vec<SemanticMatch>, String> {
    crate::ai_work_gate::direct(move || find_similar_by_photo_blocking(root, path, limit)).await
}
fn find_similar_by_photo_blocking(
    root: String,
    path: String,
    limit: usize,
) -> Result<Vec<SemanticMatch>, String> {
    crate::ai_index::require_allowed(&root, std::slice::from_ref(&path))?;
    let excluded = crate::ai_index::active_exclusions()?;
    let limit = limit.clamp(1, 100);
    let current_sha = crate::ai_models::validate_semantic_bundle()?;
    let db = database()?;
    crate::search_providers::attach_current(&db, &crate::index::current_database_path()?)?;
    crate::search_providers::prepare_scope(&db, &excluded)?;
    let query_blob: Vec<u8> = db
        .query_row(
            "SELECT a.vector FROM semantic_embeddings a JOIN visible_media m ON m.root=a.root AND m.path=a.path AND m.modified_unix=a.modified_unix JOIN ai_source_versions sv ON sv.root=a.root AND sv.path=a.path AND sv.version=m.source_version
             WHERE a.root=?1 AND a.path=?2 AND model_sha256=?3",
            params![root, path, current_sha],
            |row| row.get(0),
        )
        .map_err(|_| {
            "Index this photo with the current semantic model before searching".to_string()
        })?;
    let query = decode_f32(&query_blob)?;
    let mut statement = db
        .prepare(
            "SELECT a.path, a.vector FROM semantic_embeddings a JOIN visible_media m ON m.root=a.root AND m.path=a.path AND m.modified_unix=a.modified_unix JOIN ai_source_versions sv ON sv.root=a.root AND sv.path=a.path AND sv.version=m.source_version
             WHERE a.root=?1 AND model_sha256=?2 AND a.path<>?3",
        )
        .map_err(|e| e.to_string())?;
    let rows = statement
        .query_map(params![root, current_sha, path], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Vec<u8>>(1)?))
        })
        .map_err(|e| e.to_string())?;
    let mut matches = Vec::new();
    for row in rows {
        let (candidate_path, blob) = row.map_err(|e| e.to_string())?;
        if !crate::ai_index::allowed(&candidate_path, &excluded) {
            continue;
        }
        let candidate = decode_f32(&blob)?;
        if candidate.len() != query.len() {
            continue;
        }
        matches.push(SemanticMatch {
            path: candidate_path,
            score: cosine_similarity(&query, &candidate)?,
        });
    }
    matches.sort_by(|a, b| b.score.total_cmp(&a.score));
    matches.truncate(limit);
    Ok(matches)
}

#[tauri::command]
pub async fn ai_search_semantic_text(
    root: String,
    query: String,
    limit: usize,
    device: Option<String>,
) -> Result<Vec<SemanticMatch>, String> {
    crate::ai_gemma::validate_query(&query)?;
    crate::ai_runtime::normalized_device(device.as_deref())?;
    crate::ai_work_gate::direct_query(move || {
        search_semantic_text_blocking(root, query, limit, device)
    })
    .await
}
fn search_semantic_text_blocking(
    root: String,
    query: String,
    limit: usize,
    device: Option<String>,
) -> Result<Vec<SemanticMatch>, String> {
    crate::ai_gemma::validate_query(&query)?;
    crate::ai_runtime::normalized_device(device.as_deref())?;
    let excluded = crate::ai_index::active_exclusions()?;
    let inferred = crate::ai_text::run_semantic_text(&query, device.as_deref())?;
    let current_key = inferred.model_key;
    let query_vector = inferred.values;
    let _reading = crate::ai_work_gate::saved_results(|| false);
    let db = database()?;
    crate::search_providers::attach_current(&db, &crate::index::current_database_path()?)?;
    crate::search_providers::prepare_scope(&db, &excluded)?;
    let mut statement = db
        .prepare(
            "SELECT a.path, a.vector FROM semantic_embeddings a JOIN visible_media m ON m.root=a.root AND m.path=a.path AND m.modified_unix=a.modified_unix JOIN ai_source_versions sv ON sv.root=a.root AND sv.path=a.path AND sv.version=m.source_version
             WHERE a.root=?1 AND model_sha256=?2",
        )
        .map_err(|e| e.to_string())?;
    let rows = statement
        .query_map(params![root, current_key], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Vec<u8>>(1)?))
        })
        .map_err(|e| e.to_string())?;
    let mut matches = Vec::new();
    for row in rows {
        let (candidate_path, blob) = row.map_err(|e| e.to_string())?;
        if !crate::ai_index::allowed(&candidate_path, &excluded) {
            continue;
        }
        let candidate = decode_f32(&blob)?;
        if candidate.len() != query_vector.len() {
            continue;
        }
        matches.push(SemanticMatch {
            path: candidate_path,
            score: cosine_similarity(&query_vector, &candidate)?,
        });
    }
    matches.sort_by(|a, b| b.score.total_cmp(&a.score));
    matches.truncate(limit.clamp(1, 100));
    Ok(matches)
}

#[tauri::command]
pub fn ai_embedding_status(root: String) -> Result<EmbeddingStatus, String> {
    let current_key = crate::ai_models::validate_semantic_bundle()?;
    let current_sha = crate::ai_models::installed_model_sha256("semantic")?;
    let db = database()?;
    crate::search_providers::attach_current(&db, &crate::index::current_database_path()?)?;
    crate::search_providers::prepare_scope(&db, &crate::ai_index::active_exclusions()?)?;
    let indexed: usize = db
        .query_row(
            "SELECT COUNT(*) FROM semantic_embeddings WHERE root=?1",
            [&root],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|e| e.to_string())? as usize;
    let stale: usize = db
        .query_row(
            "SELECT COUNT(*) FROM semantic_embeddings a WHERE a.root=?1 AND (a.model_sha256<>?2 OR NOT EXISTS(SELECT 1 FROM visible_media m JOIN ai_source_versions sv ON sv.root=m.root AND sv.path=m.path AND sv.version=m.source_version WHERE m.root=a.root AND m.path=a.path AND m.modified_unix=a.modified_unix))",
            params![root, current_key],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|e| e.to_string())? as usize;
    Ok(EmbeddingStatus {
        indexed,
        stale,
        model_sha256: current_sha,
    })
}

/// One session for a bounded background service pass, not one model load per image.
pub(crate) struct IndexWorker {
    db: Connection,
    key: String,
    session: crate::ai_gemma::GemmaSession,
    /// Photos that needed the model, for checks that nothing is repeated.
    #[cfg(test)]
    encoded: usize,
}
#[cfg(test)]
#[path = "ai_index_pass_tests.rs"]
mod pass_tests;
impl IndexWorker {
    #[cfg(test)]
    pub(crate) fn for_test(
        db: Connection,
        device: &str,
        fence: &crate::ai_index::GenerationFence,
    ) -> Result<Self, String> {
        initialize(&db)?;
        let session = crate::ai_inference::semantic_image_session_checked(Some(device), || {
            fence.inference_checkpoint()
        })?;
        Ok(Self {
            db,
            key: session.model_key(),
            session,
            encoded: 0,
        })
    }
    pub(crate) fn new(
        device: &str,
        fence: &crate::ai_index::GenerationFence,
    ) -> Result<Self, String> {
        let session = crate::ai_inference::semantic_image_session_checked(Some(device), || {
            fence.inference_checkpoint()
        })?;
        fence.check()?;
        Ok(Self {
            db: database()?,
            key: session.model_key(),
            session,
            #[cfg(test)]
            encoded: 0,
        })
    }
    pub(crate) fn device(&self) -> &'static str {
        self.session.device()
    }
    pub(crate) fn process(
        &mut self,
        root: &str,
        path: &str,
        modified: i64,
        bytes: u64,
        fence: &crate::ai_index::GenerationFence,
    ) -> Result<bool, String> {
        if fence.cancelled() {
            return Ok(false);
        }
        let version = crate::source_version::capture(root, path)?;
        crate::ai_index::verify_source(root, path, modified, bytes)?;
        if fence.cancelled() {
            return Ok(false);
        }
        if embedding_is_current(&self.db, root, path, modified, &self.key, &version)? {
            return Ok(true);
        }
        let values = match same_photo_vector(&self.db, &self.key, &version)? {
            Some(values) => values,
            None => {
                #[cfg(test)]
                {
                    self.encoded += 1;
                }
                crate::ai_inference::run_semantic_image_with_session_checked(
                    &mut self.session,
                    root,
                    path,
                    &|| fence.cancelled(),
                    || fence.inference_checkpoint(),
                )?
                .values
            }
        };
        if fence.cancelled() {
            return Ok(false);
        }
        crate::ai_index::verify_source(root, path, modified, bytes)?;
        let prepared = Embedding {
            root,
            path,
            modified_unix: modified,
            model_key: &self.key,
            values: &values,
            version: &version,
        }
        .stage(&self.db)?;
        let Some(_committing) =
            crate::ai_index::commit_slot(root, path, &version, || fence.cancelled())?
        else {
            return Ok(false);
        };
        Ok(prepared.commit_if_current(fence)?.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelled_background_worker_stops_before_model_or_database_admission() {
        let (fence, invalidate) = crate::ai_index::test_generation_fence();
        invalidate();
        let error = IndexWorker::new("cpu", &fence).err().unwrap();
        assert_eq!(error, "AI indexing generation cancelled");
    }

    #[test]
    fn invalid_direct_text_search_fails_before_active_workspace_or_model_access() {
        let error =
            search_semantic_text_blocking("unused".into(), " ".into(), 10, Some("cpu".into()))
                .err()
                .unwrap();
        assert!(error.contains("500 characters"));
        let error = search_semantic_text_blocking(
            "unused".into(),
            "red square".into(),
            10,
            Some("cuda".into()),
        )
        .err()
        .unwrap();
        assert!(error.contains("preference"));
    }

    #[test]
    fn replacement_with_preserved_mtime_replaces_vector_and_rejects_old_publication() {
        let folder = std::env::temp_dir().join(format!(
            "openphoto-embedding-version-{}",
            crate::video_project::id()
        ));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("photo.jpg");
        std::fs::write(&file, b"first").unwrap();
        let time = file.metadata().unwrap().modified().unwrap();
        let root = folder.to_str().unwrap();
        let path = file.to_str().unwrap();
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE semantic_embeddings(root TEXT,path TEXT,modified_unix INTEGER,model_sha256 TEXT,dimensions INTEGER,vector BLOB,PRIMARY KEY(root,path));").unwrap();
        crate::source_version::initialize(&db).unwrap();
        let before = crate::source_version::capture(root, path).unwrap();
        store_embedding(&db, root, path, 10, "model", &[1.; 512], &before).unwrap();
        std::fs::write(&file, b"replacement has different size").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(time))
            .unwrap();
        let after = crate::source_version::capture(root, path).unwrap();
        assert!(!embedding_is_current(&db, root, path, 10, "model", &after).unwrap());
        assert!(store_embedding(&db, root, path, 10, "model", &[3.; 512], &before).is_err());
        let blob: Vec<u8> = db
            .query_row("SELECT vector FROM semantic_embeddings", [], |r| r.get(0))
            .unwrap();
        assert_eq!(decode_f32(&blob).unwrap(), vec![1.; 512]);
        store_embedding(&db, root, path, 10, "model", &[2.; 512], &after).unwrap();
        let blob: Vec<u8> = db
            .query_row("SELECT vector FROM semantic_embeddings", [], |r| r.get(0))
            .unwrap();
        assert_eq!(decode_f32(&blob).unwrap(), vec![2.; 512]);
        assert!(embedding_is_current(&db, root, path, 10, "model", &after).unwrap());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn moved_copied_and_touched_photos_reuse_the_vector_for_the_same_model_and_bytes() {
        let db = Connection::open_in_memory().unwrap();
        initialize(&db).unwrap();
        let hash = |digit: &str| digit.repeat(64);
        let version = |time: u32, digit: &str| format!("source-v1:9:{time}:0:{}", hash(digit));
        db.execute(
            "INSERT INTO semantic_embeddings VALUES('r','old.jpg',1,'model',512,?1)",
            [encode_f32(&[0.5; 512])],
        )
        .unwrap();
        db.execute(
            "INSERT INTO ai_source_versions VALUES('r','old.jpg',?1)",
            [version(1, "a")],
        )
        .unwrap();
        let find = |model: &str, version: &str| same_photo_vector(&db, model, version).unwrap();
        assert_eq!(find("model", &version(1, "a")), Some(vec![0.5; 512]));
        assert_eq!(find("model", &version(2, "a")), Some(vec![0.5; 512]));
        assert_eq!(find("model", &version(1, "b")), None, "edited bytes");
        assert_eq!(find("newer-model", &version(1, "a")), None);
        assert_eq!(find("model", &format!("legacy:{}", hash("a"))), None);
        assert_eq!(find("model", ""), None);
        let plan: String = db
            .query_row(
                "EXPLAIN QUERY PLAN SELECT 1 FROM ai_source_versions v WHERE substr(v.version,-64)='x'",
                [],
                |r| r.get(3),
            )
            .unwrap();
        assert!(plan.contains("idx_ai_content"), "{plan}");
    }

    #[test]
    fn stored_comparison_matches_the_reference_calculation() {
        for length in [1, 7, 8, 9, 512] {
            let a: Vec<f32> = (0..length).map(|i| (i as f32 * 0.37).sin() + 0.1).collect();
            let b: Vec<f32> = (0..length).map(|i| (i as f32 * 0.61).cos()).collect();
            let expected = cosine_similarity(&a, &b).unwrap();
            assert!((cosine_stored(&a, &encode_f32(&b)).unwrap() - expected).abs() < 1e-5);
        }
        assert!(cosine_stored(&[1.0], &[0; 4]).is_err());
        assert!(cosine_stored(&[1.0], &[0; 5]).is_err());
        assert!(cosine_stored(&[1.0, 2.0], &[0; 4]).is_err());
    }

    #[test]
    fn cosine_similarity_ranks_identical_vectors_highest() {
        let identical = cosine_similarity(&[1.0, 0.0], &[1.0, 0.0]).unwrap();
        let orthogonal = cosine_similarity(&[1.0, 0.0], &[0.0, 1.0]).unwrap();
        assert!(identical > orthogonal);
        assert!((identical - 1.0).abs() < 0.0001);
    }

    #[test]
    fn round_trips_embedding_bytes() {
        let source = [1.0, 0.5, -0.25];
        assert_eq!(decode_f32(&encode_f32(&source)).unwrap(), source);
    }

    #[test]
    fn encodes_embedding_values_as_little_endian_f32() {
        let bytes = encode_f32(&[1.0, 0.5]);
        assert_eq!(bytes.len(), 8);
        assert_eq!(&bytes[0..4], &1.0_f32.to_le_bytes());
        assert_eq!(&bytes[4..8], &0.5_f32.to_le_bytes());
    }
}
