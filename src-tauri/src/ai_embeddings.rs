//! Persistent local semantic image embeddings.
//! Embeddings are stored in application data and never written to original photos.
use rusqlite::{params, Connection};
use serde::Serialize;
use std::{path::Path, time::UNIX_EPOCH};

#[derive(Serialize)]
pub struct EmbeddingStatus {
    indexed: usize,
    stale: usize,
    model_sha256: String,
}

fn database() -> Result<Connection, String> {
    let directory = dirs::data_local_dir()
        .ok_or("Windows local data directory unavailable")?
        .join("Open-Photo");
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let connection =
        Connection::open(directory.join("ai-embeddings.sqlite")).map_err(|e| e.to_string())?;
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
    Ok(connection)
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

fn embedding_is_current(
    db: &Connection,
    root: &str,
    path: &str,
    modified_unix: i64,
    model_key: &str,
) -> Result<bool, String> {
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

fn store_embedding(
    db: &Connection,
    root: &str,
    path: &str,
    modified_unix: i64,
    model_key: &str,
    values: &[f32],
) -> Result<usize, String> {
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
    Ok(dimensions)
}

#[tauri::command]
pub fn ai_index_semantic_image(
    root: String,
    path: String,
    device: Option<String>,
) -> Result<usize, String> {
    let source = crate::safe_media_path(&root, &path)?;
    let modified_unix = modified_unix(&source)?;
    let model_key = crate::ai_models::validate_supported_clip_vision()?;
    let result = crate::ai_inference::run_semantic_image(root.clone(), path.clone(), device)?;
    let db = database()?;
    store_embedding(&db, &root, &path, modified_unix, &model_key, &result.values)
}

#[derive(Serialize)]
pub struct BatchEmbeddingResult {
    requested: usize,
    indexed: usize,
    skipped: usize,
    failed: usize,
    errors: Vec<String>,
}

fn index_semantic_batch_blocking(
    root: String,
    paths: Vec<String>,
    device: Option<String>,
) -> Result<BatchEmbeddingResult, String> {
    let model_key = crate::ai_models::validate_supported_clip_vision()?;
    let db = database()?;
    let mut session = crate::ai_inference::semantic_image_session(device.as_deref())?;
    let mut result = BatchEmbeddingResult {
        requested: paths.len(),
        indexed: 0,
        skipped: 0,
        failed: 0,
        errors: Vec::new(),
    };

    for path in paths {
        let source = match crate::safe_media_path(&root, &path) {
            Ok(source) => source,
            Err(error) => {
                result.failed += 1;
                result.errors.push(format!("{path}: {error}"));
                continue;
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
        match embedding_is_current(&db, &root, &path, modified_unix, &model_key) {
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
                if let Err(error) = store_embedding(
                    &db,
                    &root,
                    &path,
                    modified_unix,
                    &model_key,
                    &inference.values,
                ) {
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
) -> Result<BatchEmbeddingResult, String> {
    if paths.is_empty() || paths.len() > 5000 {
        return Err("Select between 1 and 5,000 photos per AI indexing batch".into());
    }
    tauri::async_runtime::spawn_blocking(move || index_semantic_batch_blocking(root, paths, device))
        .await
        .map_err(|e| format!("AI indexing worker failed: {e}"))?
}

fn decode_f32(bytes: &[u8]) -> Result<Vec<f32>, String> {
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

pub(crate) fn score_current_embeddings(
    space: &local_ai_contract::EmbeddingSpace,
    revision: &str,
    left: &[f32],
    right: &[f32],
) -> Result<f32, String> {
    if space.revision() != revision {
        return Err("Semantic embedding-space identity changed. Reindex before searching.".into());
    }
    let left: Vec<f64> = left.iter().map(|value| f64::from(*value)).collect();
    let right: Vec<f64> = right.iter().map(|value| f64::from(*value)).collect();
    space
        .similarity(&left, space, &right)
        .map(|score| score as f32)
        .map_err(|error| error.to_string())
}

#[derive(Serialize)]
pub struct SemanticMatch {
    path: String,
    score: f32,
}

#[tauri::command]
pub fn ai_find_similar_by_photo(
    root: String,
    path: String,
    limit: usize,
) -> Result<Vec<SemanticMatch>, String> {
    let limit = limit.clamp(1, 100);
    let current_sha = crate::ai_models::validate_supported_clip_vision()?;
    let space = crate::ai_models::semantic_embedding_space()?;
    let db = database()?;
    let query_blob: Vec<u8> = db
        .query_row(
            "SELECT vector FROM semantic_embeddings
             WHERE root=?1 AND path=?2 AND model_sha256=?3",
            params![root, path, current_sha],
            |row| row.get(0),
        )
        .map_err(|_| {
            "Index this photo with the current semantic model before searching".to_string()
        })?;
    let query = decode_f32(&query_blob)?;
    let mut statement = db
        .prepare(
            "SELECT path, vector FROM semantic_embeddings
             WHERE root=?1 AND model_sha256=?2 AND path<>?3",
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
        let candidate = decode_f32(&blob)?;
        if candidate.len() != query.len() {
            continue;
        }
        matches.push(SemanticMatch {
            path: candidate_path,
            score: score_current_embeddings(&space, &current_sha, &query, &candidate)?,
        });
    }
    matches.sort_by(|a, b| b.score.total_cmp(&a.score));
    matches.truncate(limit);
    Ok(matches)
}

#[tauri::command]
pub fn ai_search_semantic_text(
    root: String,
    query: String,
    limit: usize,
    device: Option<String>,
) -> Result<Vec<SemanticMatch>, String> {
    let current_key = crate::ai_models::validate_supported_clip_bundle()?;
    let space = crate::ai_models::semantic_embedding_space()?;
    let query_vector = crate::ai_text::run_semantic_text(&query, device.as_deref())?;
    let db = database()?;
    let mut statement = db
        .prepare(
            "SELECT path, vector FROM semantic_embeddings
             WHERE root=?1 AND model_sha256=?2",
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
        let candidate = decode_f32(&blob)?;
        if candidate.len() != query_vector.len() {
            continue;
        }
        matches.push(SemanticMatch {
            path: candidate_path,
            score: score_current_embeddings(&space, &current_key, &query_vector, &candidate)?,
        });
    }
    matches.sort_by(|a, b| b.score.total_cmp(&a.score));
    matches.truncate(limit.clamp(1, 100));
    Ok(matches)
}

#[tauri::command]
pub fn ai_embedding_status(root: String) -> Result<EmbeddingStatus, String> {
    let current_key = crate::ai_models::validate_supported_clip_vision()?;
    let current_sha = crate::ai_models::installed_model_sha256("semantic")?;
    let db = database()?;
    let indexed: usize = db
        .query_row(
            "SELECT COUNT(*) FROM semantic_embeddings WHERE root=?1",
            [&root],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|e| e.to_string())? as usize;
    let stale: usize = db
        .query_row(
            "SELECT COUNT(*) FROM semantic_embeddings WHERE root=?1 AND model_sha256<>?2",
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

#[cfg(test)]
mod tests {
    use super::{decode_f32, encode_f32, score_current_embeddings};

    #[test]
    fn legacy_identity_is_stale_until_explicit_reindex() {
        let db = rusqlite::Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE semantic_embeddings(root TEXT, path TEXT, modified_unix INTEGER,
            model_sha256 TEXT, dimensions INTEGER, vector BLOB, PRIMARY KEY(root,path));",
        )
        .unwrap();
        let legacy = format!(
            "openclip-vit-b32-oriented-v2:{}",
            crate::ai_models::SUPPORTED_CLIP_VISION_SHA256
        );
        let current = crate::ai_models::semantic_embedding_space()
            .unwrap()
            .revision();
        assert_ne!(legacy, current);
        let values = vec![1.0; 512];
        super::store_embedding(&db, "fictional-root", "synthetic.png", 1, &legacy, &values)
            .unwrap();
        assert!(
            super::embedding_is_current(&db, "fictional-root", "synthetic.png", 1, &legacy)
                .unwrap()
        );
        assert!(
            !super::embedding_is_current(&db, "fictional-root", "synthetic.png", 1, &current)
                .unwrap()
        );
        super::store_embedding(&db, "fictional-root", "synthetic.png", 1, &current, &values)
            .unwrap();
        assert!(
            super::embedding_is_current(&db, "fictional-root", "synthetic.png", 1, &current)
                .unwrap()
        );
    }

    #[test]
    fn cosine_similarity_ranks_identical_vectors_highest() {
        let space = crate::ai_models::semantic_embedding_space().unwrap();
        let mut left = vec![0.0; 512];
        left[0] = 1.0;
        let mut right = vec![0.0; 512];
        right[1] = 1.0;
        let identical = score_current_embeddings(&space, &space.revision(), &left, &left).unwrap();
        let orthogonal =
            score_current_embeddings(&space, &space.revision(), &left, &right).unwrap();
        assert!(identical > orthogonal);
        assert!((identical - 1.0).abs() < 0.0001);
    }
    #[test]
    fn shared_ranking_rejects_stale_keys_and_invalid_vectors_and_handles_extremes() {
        let space = crate::ai_models::semantic_embedding_space().unwrap();
        let vector = vec![f32::MAX; 512];
        assert!(score_current_embeddings(&space, "legacy-model-key", &vector, &vector).is_err());
        for bad in [
            vec![f32::NAN; 512],
            vec![f32::INFINITY; 512],
            vec![0.0; 512],
            vec![1.0; 511],
        ] {
            assert!(score_current_embeddings(&space, &space.revision(), &vector, &bad).is_err());
            assert!(score_current_embeddings(&space, &space.revision(), &bad, &vector).is_err());
        }
        assert!(
            (score_current_embeddings(&space, &space.revision(), &vector, &vector).unwrap() - 1.0)
                .abs()
                < 1e-6
        );
        assert!(vector.iter().all(|value| *value == f32::MAX));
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
