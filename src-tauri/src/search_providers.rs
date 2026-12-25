//! Adapters over existing local indexes; these queries never regroup People or index source files.
use crate::ai_faces::people_changes::Identities;
use crate::ai_index::normalized;
use crate::search::{self, Batch, Evidence, Kind, MAX_MATCHES};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{HashMap, HashSet};

/// ATTACH uses a fixed local index path, opened read-only; source paths never become database names.
pub(crate) fn attach_current(db: &Connection, path: &std::path::Path) -> Result<(), String> {
    if !path.is_file() {
        return Err("Sync the workspace Library before searching content indexes".into());
    }
    let uri = format!(
        "file:{}?mode=ro",
        path.to_string_lossy()
            .replace('\\', "/")
            .replace('%', "%25")
            .replace('?', "%3F")
            .replace('#', "%23")
    );
    db.execute("ATTACH DATABASE ?1 AS current_media", [uri])
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Exclude before ranking/scan caps. Normal filesystem metadata remains untouched.
pub(crate) fn prepare_scope(db: &Connection, excluded: &[String]) -> Result<(), String> {
    prepare_scope_until(db, excluded, || false).map(|_| ())
}

fn prepare_scope_until(
    db: &Connection,
    excluded: &[String],
    cancelled: impl Fn() -> bool,
) -> Result<bool, String> {
    if cancelled() {
        return Ok(false);
    }
    // Keep the previous scope usable when a refresh is cancelled partway through.
    let tx = db.unchecked_transaction().map_err(|e| e.to_string())?;
    // SQLite lower() is ASCII-only. Resolve Windows/Unicode path policy in Rust,
    // then apply indexed anti-joins before provider limits.
    tx.execute_batch("CREATE TEMP TABLE IF NOT EXISTS blocked_ai_roots(root TEXT PRIMARY KEY); CREATE TEMP TABLE IF NOT EXISTS blocked_ai_paths(root TEXT,path TEXT,PRIMARY KEY(root,path)); DELETE FROM blocked_ai_roots; DELETE FROM blocked_ai_paths;").map_err(|e|e.to_string())?;
    if !excluded.is_empty() {
        let folders: Vec<_> = excluded.iter().map(|folder| normalized(folder)).collect();
        let blocked = |path: &str| {
            folders
                .iter()
                .any(|folder| path == folder || below_folder(path, folder))
        };
        let mut block_path = tx
            .prepare("INSERT OR IGNORE INTO blocked_ai_paths VALUES(?1,?2)")
            .map_err(|e| e.to_string())?;
        let mut statement = tx
            .prepare("SELECT DISTINCT root FROM current_media.media")
            .map_err(|e| e.to_string())?;
        let roots = statement
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        for root in roots {
            if cancelled() {
                return Ok(false);
            }
            let root = root.map_err(|e| e.to_string())?;
            let normalized_root = normalized(&root);
            if blocked(&normalized_root) {
                tx.execute("INSERT INTO blocked_ai_roots VALUES(?1)", [&root])
                    .map_err(|e| e.to_string())?;
                continue;
            }
            if !folders
                .iter()
                .any(|folder| below_folder(folder, &normalized_root))
            {
                continue;
            }
            let mut paths = tx
                .prepare("SELECT path FROM current_media.media WHERE root=?1")
                .map_err(|e| e.to_string())?;
            for row in paths
                .query_map([&root], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?
            {
                if cancelled() {
                    return Ok(false);
                }
                let path = row.map_err(|e| e.to_string())?;
                if blocked(&normalized(&path)) {
                    block_path
                        .execute(params![root, path])
                        .map_err(|e| e.to_string())?;
                }
            }
        }
    }
    tx.execute_batch("CREATE TEMP VIEW IF NOT EXISTS visible_media AS SELECT * FROM current_media.media m WHERE NOT EXISTS(SELECT 1 FROM blocked_ai_roots b WHERE b.root=m.root) AND NOT EXISTS(SELECT 1 FROM blocked_ai_paths b WHERE b.root=m.root AND b.path=m.path);").map_err(|e|e.to_string())?;
    if cancelled() {
        return Ok(false);
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(true)
}

fn below_folder(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|suffix| suffix.starts_with('/'))
}

pub(crate) fn ocr(
    roots: &[String],
    query: &[String],
    excluded: &[String],
    cancelled: impl Fn() -> bool,
) -> Result<Batch, String> {
    {
        let Some(_reading) = crate::ai_work_gate::saved_results(&cancelled) else {
            return Ok(Batch::default());
        };
        let db = crate::ai_ocr::database()?;
        attach_current(&db, &crate::index::current_database_path()?)?;
        if !prepare_scope_until(&db, excluded, &cancelled)? {
            return Ok(Batch::default());
        }
        ocr_from(&db, roots, query, cancelled)
    }
}
/// Map the file instead of copying every page. A request only: SQLite reads
/// normally where it cannot map.
fn map_file(db: &Connection) {
    let _ = db.pragma_update_and_check(None, "mmap_size", 2_i64 << 30, |_| Ok(()));
}

/// One indexed row that matched and still describes the current file.
struct Current {
    row: i64,
    root: String,
    path: String,
    modified_unix: i64,
}

/// Every provider reads its whole table in storage order, keeps the row ids that
/// match, and only then checks those rows against the library. Joining first
/// needs a sort of all rows, which is why the scans used to stop at 50,000.
fn current<'a>(
    db: &'a Connection,
    table: &str,
) -> Result<impl FnMut(i64) -> Result<Option<Current>, String> + 'a, String> {
    let mut statement = db.prepare(&format!("SELECT a.root,a.path,a.modified_unix FROM {table} a JOIN visible_media m ON m.root=a.root AND m.path=a.path AND m.modified_unix=a.modified_unix JOIN ai_source_versions sv ON sv.root=a.root AND sv.path=a.path AND sv.version=m.source_version WHERE a.rowid=?1")).map_err(|e|e.to_string())?;
    Ok(move |row| {
        statement
            .query_row([row], |r| {
                Ok(Current {
                    row,
                    root: r.get(0)?,
                    path: r.get(1)?,
                    modified_unix: r.get(2)?,
                })
            })
            .optional()
            .map_err(|e| e.to_string())
    })
}

fn ocr_from(
    db: &Connection,
    roots: &[String],
    query: &[String],
    cancelled: impl Fn() -> bool,
) -> Result<Batch, String> {
    let words: Vec<String> = query
        .iter()
        .map(|term| search::normalize_text(term))
        .filter(|term| !term.is_empty())
        .collect();
    let mut batch = Batch::default();
    if words.is_empty() {
        return Ok(batch);
    }
    let matching = |text: &str| -> Vec<String> {
        let normalized = search::normalize_text(text);
        words
            .iter()
            .filter(|word| normalized.contains(word.as_str()))
            .cloned()
            .collect()
    };
    let roots = serde_json::to_string(roots).map_err(|e| e.to_string())?;
    map_file(db);
    // All steps read one snapshot, so a row cannot change its meaning meanwhile.
    let tx = db.unchecked_transaction().map_err(|e| e.to_string())?;
    let mut matched = Vec::new();
    {
        let mut statement = tx.prepare("SELECT a.rowid,a.text FROM ocr_index a WHERE +a.recognizer_key=?2 AND +a.root IN (SELECT value FROM json_each(?1))").map_err(|e|e.to_string())?;
        let mut rows = statement
            .query(params![roots, crate::ai_models::ocr_recognizer_key()])
            .map_err(|e| e.to_string())?;
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            if cancelled() {
                return Ok(Batch::default());
            }
            let text = row.get_ref(1).map_err(|e| e.to_string())?;
            if !matching(text.as_str().map_err(|e| e.to_string())?).is_empty() {
                matched.push(row.get::<_, i64>(0).map_err(|e| e.to_string())?);
            }
        }
    }
    let mut found = Vec::new();
    let mut check = current(&tx, "ocr_index")?;
    for row in matched {
        if cancelled() {
            return Ok(Batch::default());
        }
        found.extend(check(row)?);
    }
    found.sort_unstable_by(|a, b| (&a.root, &a.path).cmp(&(&b.root, &b.path)));
    batch.truncated = found.len() > MAX_MATCHES;
    found.truncate(MAX_MATCHES);
    let mut statement = tx
        .prepare("SELECT text FROM ocr_index WHERE rowid=?1")
        .map_err(|e| e.to_string())?;
    for item in found {
        if cancelled() {
            return Ok(Batch::default());
        }
        let text: String = statement
            .query_row([item.row], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let matched_terms = matching(&text);
        batch.evidence.push(Evidence {
            root: item.root,
            path: item.path,
            modified_unix: item.modified_unix,
            kind: Kind::Ocr,
            text: search::excerpt(&text, &matched_terms),
            matched_terms,
            score: 1.0,
            timestamp_seconds: None,
        });
    }
    Ok(batch)
}
pub(crate) fn people(
    workspace: &str,
    roots: &[String],
    query: &str,
    excluded: &[String],
    cancelled: impl Fn() -> bool,
) -> Result<Batch, String> {
    {
        let Some(_reading) = crate::ai_work_gate::saved_results(&cancelled) else {
            return Ok(Batch::default());
        };
        let db = crate::ai_faces::database()?;
        attach_current(&db, &crate::index::current_database_path()?)?;
        if !prepare_scope_until(&db, excluded, &cancelled)? {
            return Ok(Batch::default());
        }
        let identities = Identities::load(&db, workspace)?;
        people_with(&db, &identities, roots, query, cancelled)
    }
}
#[cfg(test)]
fn people_from(
    db: &Connection,
    roots: &[String],
    query: &str,
    cancelled: impl Fn() -> bool,
) -> Result<Batch, String> {
    people_with(db, &Identities::default(), roots, query, cancelled)
}
/// Merged faces are found under the kept person's name. Hidden people are not found.
pub(crate) fn people_with(
    db: &Connection,
    identities: &Identities,
    roots: &[String],
    query: &str,
    cancelled: impl Fn() -> bool,
) -> Result<Batch, String> {
    let words = search::terms(query);
    let key = format!(
        "sface-2021dec:{}:{}",
        crate::image_decode::POLICY,
        crate::ai_models::SUPPORTED_SFACE_SHA256
    );
    let mut batch = Batch::default();
    map_file(db);
    let tx = db.unchecked_transaction().map_err(|e| e.to_string())?;
    // Named people are few. Without a matching name there is nothing to scan.
    let names: HashMap<String, String> = {
        let mut statement = tx.prepare("SELECT f.face_key,p.name,p.id FROM person_faces f JOIN people p ON p.id=f.person_id WHERE trim(p.name)<>'' OR p.id IN (SELECT value FROM json_each(?1))").map_err(|e|e.to_string())?;
        let merged = serde_json::to_string(&identities.merged()).map_err(|e| e.to_string())?;
        let mut rows = statement.query([merged]).map_err(|e| e.to_string())?;
        let mut names = HashMap::new();
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            if cancelled() {
                return Ok(Batch::default());
            }
            let name: String = row.get(1).map_err(|e| e.to_string())?;
            let person: String = row.get(2).map_err(|e| e.to_string())?;
            let Some((_, name)) = identities.shown(&person, &name) else {
                continue;
            };
            let normalized = search::normalize_text(name);
            if words.iter().any(|word| normalized.contains(word)) {
                names.insert(row.get(0).map_err(|e| e.to_string())?, name.to_string());
            }
        }
        names
    };
    if names.is_empty() {
        return Ok(batch);
    }
    let mut matched = Vec::new();
    {
        let mut statement = tx.prepare("SELECT a.rowid,a.vector,a.face_index FROM face_embeddings a WHERE +a.embedder_key=?2 AND a.dimensions=128 AND length(a.vector)=512 AND +a.root IN (SELECT value FROM json_each(?1))").map_err(|e|e.to_string())?;
        let mut rows = statement
            .query(params![
                serde_json::to_string(roots).map_err(|e| e.to_string())?,
                key
            ])
            .map_err(|e| e.to_string())?;
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            if cancelled() {
                return Ok(Batch::default());
            }
            let vector = row.get_ref(1).map_err(|e| e.to_string())?;
            let vector = vector.as_blob().map_err(|e| e.to_string())?;
            if let Some(name) = names.get(&crate::ai_faces::face_key(&key, vector)) {
                matched.push((
                    row.get::<_, i64>(0).map_err(|e| e.to_string())?,
                    row.get::<_, i64>(2).map_err(|e| e.to_string())?,
                    name,
                ));
            }
        }
    }
    let mut found = Vec::new();
    let mut check = current(&tx, "face_embeddings")?;
    for (row, face, name) in matched {
        if cancelled() {
            return Ok(Batch::default());
        }
        found.extend(check(row)?.map(|item| (item, face, name)));
    }
    found
        .sort_unstable_by(|(a, x, _), (b, y, _)| (&a.root, &a.path, x).cmp(&(&b.root, &b.path, y)));
    let mut seen = HashSet::new();
    for (item, _, name) in found {
        if !seen.insert((item.root.clone(), item.path.clone(), name)) {
            continue;
        }
        if batch.evidence.len() == MAX_MATCHES {
            batch.truncated = true;
            break;
        }
        batch.evidence.push(Evidence {
            root: item.root,
            path: item.path,
            modified_unix: item.modified_unix,
            kind: Kind::Person,
            text: name.chars().take(200).collect(),
            matched_terms: Vec::new(),
            score: 1.0,
            timestamp_seconds: None,
        });
    }
    Ok(batch)
}
/// The photo and video index, opened for one search.
pub(crate) struct PhotoIndex(Connection);
impl PhotoIndex {
    /// None once cancelled. Needs `saved_results`.
    fn open(excluded: &[String], cancelled: impl Fn() -> bool) -> Result<Option<Self>, String> {
        let db = crate::ai_embeddings::database()?;
        attach_current(&db, &crate::index::current_database_path()?)?;
        Ok(prepare_scope_until(&db, excluded, cancelled)?.then_some(Self(db)))
    }
    /// Fills the time until the query is ready. Results never depend on it: the
    /// search still reads its own snapshot, and opens the index itself after None.
    pub(crate) fn prepare(
        excluded: &[String],
        cancelled: impl Fn() -> bool,
        ready: impl Fn() -> bool,
    ) -> Option<Self> {
        let stop = || cancelled() || ready();
        let reading = || crate::ai_work_gate::saved_results(stop);
        let index = {
            let _reading = reading()?;
            Self::open(excluded, &cancelled).ok()??
        };
        map_vectors(&index.0, stop, reading).ok()?;
        Some(index)
    }
}
/// Visits every stored vector once, so that the ranking finds the mapped pages in
/// memory. Keeps no rows and no transaction. Recognition can commit between the
/// short batches, because `reading` is released for longer than it polls.
fn map_vectors<R>(
    db: &Connection,
    stop: impl Fn() -> bool,
    reading: impl Fn() -> Option<R>,
) -> rusqlite::Result<()> {
    const ROWS: i64 = 4000;
    map_file(db);
    for table in ["semantic_embeddings", "video_frames"] {
        let mut statement = db.prepare(&format!(
            "SELECT rowid,length(+vector) FROM {table} WHERE rowid>?1 ORDER BY rowid LIMIT {ROWS}"
        ))?;
        let (mut last, mut count) = (i64::MIN, ROWS);
        while count == ROWS {
            count = 0;
            let Some(held) = reading() else {
                return Ok(());
            };
            let mut rows = statement.query([last])?;
            while let Some(row) = rows.next()? {
                if stop() {
                    return Ok(());
                }
                last = row.get(0)?;
                count += 1;
            }
            drop(rows);
            drop(held);
            for _ in 0..8 {
                if stop() {
                    return Ok(());
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
    }
    Ok(())
}
pub(crate) fn semantic(
    prepared: Option<PhotoIndex>,
    roots: &[String],
    vector: &[f32],
    excluded: &[String],
    cancelled: impl Fn() -> bool,
) -> Result<Batch, String> {
    {
        let Some(_reading) = crate::ai_work_gate::saved_results(&cancelled) else {
            return Ok(Batch::default());
        };
        let index = match prepared {
            Some(index) => Some(index),
            None => PhotoIndex::open(excluded, &cancelled)?,
        };
        let Some(PhotoIndex(db)) = index else {
            return Ok(Batch::default());
        };
        let mut photos = semantic_from(&db, roots, vector, &cancelled)?;
        if cancelled() {
            return Ok(Batch::default());
        }
        let videos = video_semantic_from(&db, roots, vector, &cancelled)?;
        photos.truncated |= videos.truncated;
        photos.evidence.extend(videos.evidence);
        photos
            .evidence
            .sort_by(|a, b| b.score.total_cmp(&a.score).then(a.path.cmp(&b.path)));
        let mut parents = HashMap::new();
        let mut kept = vec![];
        for item in photos.evidence {
            let id = (item.root.clone(), item.path.clone());
            if !parents.contains_key(&id) && parents.len() >= 200 {
                photos.truncated = true;
                continue;
            }
            let count = parents.entry(id).or_insert(0);
            if *count < 5 {
                *count += 1;
                kept.push(item);
            }
        }
        photos.evidence = kept;
        Ok(photos)
    }
}
/// Most matches a photo search returns.
const PHOTO_MATCHES: usize = 200;

/// Rank every stored vector first, then confirm the best ones are current.
pub(crate) fn semantic_from(
    db: &Connection,
    roots: &[String],
    vector: &[f32],
    cancelled: impl Fn() -> bool,
) -> Result<Batch, String> {
    let roots = serde_json::to_string(roots).map_err(|e| e.to_string())?;
    map_file(db);
    // Both steps read one snapshot, so a photo indexed meanwhile cannot take
    // over a row that was scored for another one.
    let tx = db.unchecked_transaction().map_err(|e| e.to_string())?;
    let mut ranked: Vec<(f32, i64)> = Vec::new();
    {
        // The unary plus keeps this a plain pass over the table.
        let mut statement = tx.prepare("SELECT a.rowid,a.vector FROM semantic_embeddings a WHERE +a.model_sha256=?2 AND a.dimensions=512 AND length(a.vector)=2048 AND +a.root IN (SELECT value FROM json_each(?1))").map_err(|e|e.to_string())?;
        let mut rows = statement
            .query(params![roots, crate::ai_gemma::key()])
            .map_err(|e| e.to_string())?;
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            if cancelled() {
                return Ok(Batch::default());
            }
            let blob = row.get_ref(1).map_err(|e| e.to_string())?;
            let blob = blob.as_blob().map_err(|e| e.to_string())?;
            let score = crate::ai_embeddings::cosine_stored(vector, blob)?;
            if score.is_finite() && score >= 0.2 {
                ranked.push((score, row.get(0).map_err(|e| e.to_string())?));
            }
        }
    }
    ranked.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut batch = Batch::default();
    let mut check = current(&tx, "semantic_embeddings")?;
    for (score, row) in ranked {
        if cancelled() {
            return Ok(Batch::default());
        }
        // Equal scores are ordered by path, so read all of them before stopping.
        if batch.evidence.len() > PHOTO_MATCHES
            && batch.evidence.last().is_some_and(|last| last.score > score)
        {
            break;
        }
        let Some(item) = check(row)? else {
            continue;
        };
        batch.evidence.push(Evidence {
            root: item.root,
            path: item.path,
            modified_unix: item.modified_unix,
            kind: Kind::Semantic,
            text: String::new(),
            matched_terms: Vec::new(),
            score,
            timestamp_seconds: None,
        });
    }
    batch
        .evidence
        .sort_by(|a, b| b.score.total_cmp(&a.score).then(a.path.cmp(&b.path)));
    if batch.evidence.len() > PHOTO_MATCHES {
        batch.truncated = true;
        batch.evidence.truncate(PHOTO_MATCHES);
    }
    Ok(batch)
}

/// Most videos a search returns, and the most moments shown for each.
const VIDEO_MATCHES: usize = 200;
const VIDEO_MOMENTS: usize = 5;

/// Rank every frame, pick the videos of the best current frames, then read the
/// best moments of only those videos.
fn video_semantic_from(
    db: &Connection,
    roots: &[String],
    vector: &[f32],
    cancelled: impl Fn() -> bool,
) -> Result<Batch, String> {
    let roots = serde_json::to_string(roots).map_err(|e| e.to_string())?;
    let model = crate::video_semantic::key();
    let score = |blob: rusqlite::types::ValueRef| -> Result<Option<f32>, String> {
        let blob = blob.as_blob().map_err(|e| e.to_string())?;
        let score = crate::ai_embeddings::cosine_stored(vector, blob)?;
        Ok((score.is_finite() && score >= 0.2).then_some(score))
    };
    map_file(db);
    let tx = db.unchecked_transaction().map_err(|e| e.to_string())?;
    let mut ranked: Vec<(f32, i64)> = Vec::new();
    {
        let mut statement = tx.prepare("SELECT v.rowid,v.vector FROM video_frames v WHERE +v.model=?2 AND length(v.vector)=2048 AND v.seconds>=0 AND +v.root IN (SELECT value FROM json_each(?1))").map_err(|e|e.to_string())?;
        let mut rows = statement
            .query(params![roots, model])
            .map_err(|e| e.to_string())?;
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            if cancelled() {
                return Ok(Batch::default());
            }
            if let Some(score) = score(row.get_ref(1).map_err(|e| e.to_string())?)? {
                ranked.push((score, row.get(0).map_err(|e| e.to_string())?));
            }
        }
    }
    ranked.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    // Frames of an unfinished pass have no matching state row.
    let mut statement = tx.prepare("SELECT v.root,v.path,v.modified FROM video_frames v JOIN video_index_state s ON s.root=v.root AND s.path=v.path AND s.modified=v.modified AND s.bytes=v.bytes AND s.model=v.model JOIN visible_media m ON m.root=v.root AND m.path=v.path AND m.modified_unix=v.modified AND m.bytes=v.bytes JOIN ai_source_versions sv ON sv.root=v.root AND sv.path=v.path AND sv.version=m.source_version WHERE v.rowid=?1").map_err(|e|e.to_string())?;
    let mut videos: Vec<(f32, String, String, i64)> = Vec::new();
    let mut seen = HashSet::new();
    for (score, row) in ranked {
        if cancelled() {
            return Ok(Batch::default());
        }
        // Equal scores are ordered by path, so read all of them before stopping.
        if videos.len() > VIDEO_MATCHES && videos.last().is_some_and(|last| last.0 > score) {
            break;
        }
        let video = statement
            .query_row([row], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((root, path, modified)): Option<(String, String, i64)> = video else {
            continue;
        };
        if seen.insert((root.clone(), path.clone())) {
            videos.push((score, root, path, modified));
        }
    }
    videos.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.2.cmp(&b.2)));
    let mut batch = Batch {
        truncated: videos.len() > VIDEO_MATCHES,
        ..Default::default()
    };
    videos.truncate(VIDEO_MATCHES);
    let mut statement = tx.prepare("SELECT seconds,vector FROM video_frames WHERE root=?1 AND path=?2 AND model=?3 AND length(vector)=2048 AND seconds>=0 ORDER BY seconds").map_err(|e|e.to_string())?;
    for (_, root, path, modified_unix) in videos {
        if cancelled() {
            return Ok(Batch::default());
        }
        let mut moments: Vec<(f32, f64)> = Vec::new();
        let mut rows = statement
            .query(params![root, path, model])
            .map_err(|e| e.to_string())?;
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            let seconds: f64 = row.get(0).map_err(|e| e.to_string())?;
            if let Some(score) = score(row.get_ref(1).map_err(|e| e.to_string())?)? {
                if seconds.is_finite() {
                    moments.push((score, seconds));
                }
            }
        }
        moments.sort_by(|a, b| b.0.total_cmp(&a.0));
        moments.truncate(VIDEO_MOMENTS);
        batch
            .evidence
            .extend(moments.into_iter().map(|(score, seconds)| Evidence {
                root: root.clone(),
                path: path.clone(),
                modified_unix,
                kind: Kind::VideoSemantic,
                text: String::new(),
                matched_terms: vec![],
                score,
                timestamp_seconds: Some(seconds),
            }));
    }
    Ok(batch)
}

#[cfg(test)]
#[path = "typed_search_tests.rs"]
mod typed_search_tests;
#[cfg(test)]
mod tests {
    use super::*;
    fn db() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("ATTACH DATABASE ':memory:' AS current_media; CREATE TABLE current_media.media(root TEXT,path TEXT,modified_unix INTEGER,bytes INTEGER DEFAULT 0,source_version TEXT DEFAULT 'fixture-v1',PRIMARY KEY(root,path));").unwrap();
        db.execute_batch("CREATE TABLE ocr_index(root TEXT,path TEXT,modified_unix INTEGER,text TEXT,recognizer_key TEXT);CREATE TABLE face_embeddings(root TEXT,path TEXT,modified_unix INTEGER,vector BLOB,embedder_key TEXT,dimensions INTEGER,face_index INTEGER);CREATE TABLE people(id TEXT PRIMARY KEY,name TEXT);CREATE TABLE person_faces(face_key TEXT PRIMARY KEY,person_id TEXT);CREATE TABLE semantic_embeddings(root TEXT,path TEXT,modified_unix INTEGER,vector BLOB,model_sha256 TEXT,dimensions INTEGER);").unwrap();
        crate::video_semantic::initialize(&db).unwrap();
        prepare_scope(&db, &[]).unwrap();
        db
    }
    fn seed_versions(db: &Connection) {
        db.execute("INSERT OR IGNORE INTO ai_source_versions SELECT root,path,source_version FROM current_media.media", []).unwrap();
    }
    fn vector(value: f32, size: usize) -> Vec<u8> {
        (0..size).flat_map(|_| value.to_le_bytes()).collect()
    }
    #[test]
    fn video_matches_require_committed_current_frames_and_return_parent_timestamps() {
        let db = db();
        let key = crate::video_semantic::key();
        let blob = vector(1., 512);
        db.execute_batch("INSERT INTO current_media.media(root,path,modified_unix,bytes) VALUES('C:/r','C:/r/one.mp4',10,100),('C:/r','C:/r/hidden/two.mp4',10,100);").unwrap();
        for path in ["C:/r/one.mp4", "C:/r/hidden/two.mp4"] {
            db.execute(
                "INSERT INTO video_frames VALUES('C:/r',?1,10,100,?2,2.5,?3)",
                params![path, key, blob],
            )
            .unwrap();
            db.execute(
                "INSERT INTO video_index_state VALUES('C:/r',?1,10,100,?2)",
                params![path, key],
            )
            .unwrap();
        }
        prepare_scope(&db, &["C:/r/hidden".into()]).unwrap();
        seed_versions(&db);
        let result = video_semantic_from(&db, &["C:/r".into()], &[1.; 512], || false).unwrap();
        assert_eq!(result.evidence.len(), 1);
        assert_eq!(result.evidence[0].timestamp_seconds, Some(2.5));
        db.execute("DELETE FROM video_index_state", []).unwrap();
        assert!(
            video_semantic_from(&db, &["C:/r".into()], &[1.; 512], || false)
                .unwrap()
                .evidence
                .is_empty()
        );
    }
    #[test]
    fn exclusion_paths_use_unicode_case_folding_before_query_limits() {
        let db = db();
        db.execute_batch("INSERT INTO current_media.media(root,path,modified_unix) VALUES('C:/ФОТО','C:/ФОТО/СЕКРЕТ/one.jpg',10),('C:/ФОТО','C:/ФОТО/other.jpg',10);").unwrap();
        prepare_scope(&db, &["c:/фото/секрет".into()]).unwrap();
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM visible_media", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
    }
    #[test]
    fn excluded_subfolders_are_filtered_before_content_scan_limits() {
        let db = db();
        db.execute_batch("INSERT INTO current_media.media(root,path,modified_unix) VALUES('C:/Photos','C:/Photos/Private/one.jpg',10),('C:/Photos','C:/Photos/Public/two.jpg',10),('C:/Photos','C:/Photos/Private-other/three.jpg',10);").unwrap();
        prepare_scope(&db, &["c:\\photos\\private".into()]).unwrap();
        let count: i64 = db
            .query_row("SELECT COUNT(*) FROM visible_media", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 2);
        prepare_scope(&db, &[]).unwrap();
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM visible_media", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            3
        );
    }

    #[test]
    fn cancelled_scope_restores_the_previous_exclusions_and_can_be_retried() {
        let db = db();
        db.execute_batch(
            "INSERT INTO current_media.media(root,path,modified_unix) VALUES
               ('C:/Photos','C:/Photos/Private/one.jpg',10),
               ('C:/Photos','C:/Photos/Public/two.jpg',10),
               ('C:/Photos','C:/Photos/Public/three.jpg',10);",
        )
        .unwrap();
        prepare_scope(&db, &["C:/Photos/Public".into()]).unwrap();
        let visible = || {
            db.query_row("SELECT min(path), count(*) FROM visible_media", [], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, usize>(1)?))
            })
            .unwrap()
        };
        let polls = std::cell::Cell::new(0);
        let excluded = ["c:/photos/private".into()];
        assert!(!prepare_scope_until(&db, &excluded, || {
            polls.set(polls.get() + 1);
            polls.get() == 4
        })
        .unwrap());
        assert_eq!(visible(), ("C:/Photos/Private/one.jpg".into(), 1));
        assert!(prepare_scope_until(&db, &excluded, || false).unwrap());
        assert_eq!(visible(), ("C:/Photos/Public/three.jpg".into(), 2));
    }
    #[test]
    fn ocr_scope_model_keys_cancellation_and_long_text_terms_are_preserved() {
        let db = db();
        let key = crate::ai_models::ocr_recognizer_key();
        let legacy = format!(
            "ppocrv4-en-rec-mobile:{}:{}",
            crate::image_decode::POLICY,
            crate::ai_models::SUPPORTED_OCR_RECOGNIZER_SHA256
        );
        let previous_crop = format!(
            "ppocrv4-en-rec-mobile:{}:ctc-v2:{}",
            crate::image_decode::POLICY,
            crate::ai_models::SUPPORTED_OCR_RECOGNIZER_SHA256
        );
        for (root, path, model, text) in [
            ("other", "foreign", key.as_str(), "burger"),
            ("r", "stale", legacy.as_str(), "burger"),
            ("r", "previous-crop", previous_crop.as_str(), "burger"),
            ("r", "one", key.as_str(), "ＢＵＲＧＥＲ at lunch"),
        ] {
            db.execute(
                "INSERT INTO ocr_index VALUES(?1,?2,10,?3,?4)",
                params![root, path, text, model],
            )
            .unwrap();
        }
        let text = "x ".repeat(1000) + " cream dessert";
        db.execute(
            "INSERT INTO ocr_index VALUES('r','two',10,?1,?2)",
            params![text, key],
        )
        .unwrap();
        db.execute_batch("INSERT INTO current_media.media(root,path,modified_unix) VALUES('r','one',10),('r','two',10),('r','stale',10),('r','previous-crop',10);")
            .unwrap();
        let roots = vec!["r".into()];
        seed_versions(&db);
        let batch = ocr_from(&db, &roots, &search::terms("burger cream"), || false).unwrap();
        assert_eq!(batch.evidence.len(), 2);
        assert_eq!(batch.evidence[0].path, "one");
        assert!(batch.evidence[0].text.contains("ＢＵＲＧＥＲ"));
        assert_eq!(batch.evidence[1].matched_terms, vec!["cream"]);
        assert!(batch.evidence[1].text.contains("cream"));
        assert!(ocr_from(&db, &roots, &search::terms("burger"), || true)
            .unwrap()
            .evidence
            .is_empty());
        assert!(ocr_from(&db, &[], &search::terms("burger"), || false)
            .unwrap()
            .evidence
            .is_empty());
    }
    #[test]
    fn named_people_search_uses_existing_identities_without_regrouping_and_scopes_faces_first() {
        let db = db();
        let key = format!(
            "sface-2021dec:{}:{}",
            crate::image_decode::POLICY,
            crate::ai_models::SUPPORTED_SFACE_SHA256
        );
        let blob = vector(1.0, 128);
        let face_key = crate::ai_faces::face_key(&key, &blob);
        db.execute("INSERT INTO people VALUES('person','Ｚｏｅ̈   Lee')", [])
            .unwrap();
        db.execute("INSERT INTO person_faces VALUES(?1,'person')", [face_key])
            .unwrap();
        for (root, path) in [("other", "foreign"), ("r", "local")] {
            db.execute(
                "INSERT INTO face_embeddings VALUES(?1,?2,10,?3,?4,128,0)",
                params![root, path, blob, key],
            )
            .unwrap();
        }
        db.execute_batch(
            "INSERT INTO current_media.media(root,path,modified_unix) VALUES('r','local',10);",
        )
        .unwrap();
        seed_versions(&db);
        let batch = people_from(&db, &["r".into()], "ZOË", || false).unwrap();
        assert_eq!(batch.evidence.len(), 1);
        assert_eq!(batch.evidence[0].path, "local");
        assert_eq!(batch.evidence[0].text, "Ｚｏｅ̈   Lee");
        assert!(people_from(&db, &["r".into()], "Unknown", || false)
            .unwrap()
            .evidence
            .is_empty());
        assert_eq!(
            db.query_row("SELECT count(*) FROM people", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
    }
    #[test]
    fn semantic_candidates_are_ranked_across_allowed_roots_with_one_query_vector() {
        let db = db();
        let key = crate::ai_gemma::key();
        let same = vector(1.0, 512);
        let opposite = vector(-1.0, 512);
        for (root, path, blob, model) in [
            ("other", "foreign", &same, key.as_str()),
            ("a", "a", &opposite, key.as_str()),
            ("b", "best", &same, key.as_str()),
            ("a", "stale", &same, "old-model"),
        ] {
            db.execute(
                "INSERT INTO semantic_embeddings VALUES(?1,?2,10,?3,?4,512)",
                params![root, path, blob, model],
            )
            .unwrap();
        }
        db.execute_batch(
            "INSERT INTO current_media.media(root,path,modified_unix) VALUES('a','a',10),('b','best',10),('a','stale',10);",
        )
        .unwrap();
        seed_versions(&db);
        let batch =
            semantic_from(&db, &["a".into(), "b".into()], &vec![1.0; 512], || false).unwrap();
        assert_eq!(batch.evidence.len(), 1);
        assert_eq!(batch.evidence[0].path, "best");
        assert!(batch.evidence[0].score > 0.99);
    }
    #[test]
    fn better_scores_from_stale_or_hidden_photos_never_crowd_out_current_ones() {
        let db = db();
        let key = crate::ai_gemma::key();
        let weaker = [vector(1.0, 256), vector(0.0, 256)].concat();
        let add = |path: &str, blob: &[u8]| {
            db.execute(
                "INSERT INTO semantic_embeddings VALUES('r',?1,10,?2,?3,512)",
                params![path, blob, key],
            )
            .unwrap();
        };
        for i in 0..300 {
            add(&format!("r/deleted/{i}"), &vector(1.0, 512));
            add(&format!("r/hidden/{i}"), &vector(1.0, 512));
            db.execute(
                "INSERT INTO current_media.media(root,path,modified_unix) VALUES('r',?1,10)",
                [format!("r/hidden/{i}")],
            )
            .unwrap();
        }
        for i in 0..250 {
            add(&format!("r/current/{i:03}"), &weaker);
            db.execute(
                "INSERT INTO current_media.media(root,path,modified_unix) VALUES('r',?1,10)",
                [format!("r/current/{i:03}")],
            )
            .unwrap();
        }
        seed_versions(&db);
        prepare_scope(&db, &["r/hidden".into()]).unwrap();
        let batch = semantic_from(&db, &["r".into()], &[1.0; 512], || false).unwrap();
        assert!(batch.truncated);
        assert_eq!(batch.evidence.len(), 200);
        // Equal scores keep path order, also at the cut.
        assert_eq!(batch.evidence[0].path, "r/current/000");
        assert_eq!(batch.evidence[199].path, "r/current/199");
        assert!(semantic_from(&db, &["r".into()], &[1.0; 512], || true)
            .unwrap()
            .evidence
            .is_empty());
    }
    #[test]
    fn matches_beyond_fifty_thousand_rows_are_found_in_text_people_and_videos() {
        let mut db = db();
        let people_key = format!(
            "sface-2021dec:{}:{}",
            crate::image_decode::POLICY,
            crate::ai_models::SUPPORTED_SFACE_SHA256
        );
        let (other, face) = (vector(0.5, 128), vector(1.0, 128));
        let (away, toward) = (vector(-1.0, 512), vector(1.0, 512));
        let tx = db.transaction().unwrap();
        let last = 50_010;
        for i in 0..=last {
            let path = format!("r/{i:06}");
            let hit = i == last;
            // Every row is current, so only its position could hide the last one.
            tx.prepare_cached(
                "INSERT INTO current_media.media(root,path,modified_unix) VALUES('r',?1,10)",
            )
            .unwrap()
            .execute([&path])
            .unwrap();
            tx.prepare_cached("INSERT INTO ocr_index VALUES('r',?1,10,?2,?3)")
                .unwrap()
                .execute(params![
                    path,
                    if hit { "Harbour" } else { "street" },
                    crate::ai_models::ocr_recognizer_key()
                ])
                .unwrap();
            tx.prepare_cached("INSERT INTO face_embeddings VALUES('r',?1,10,?2,?3,128,0)")
                .unwrap()
                .execute(params![path, if hit { &face } else { &other }, people_key])
                .unwrap();
            tx.prepare_cached("INSERT INTO video_frames VALUES('r',?1,10,0,?2,1.5,?3)")
                .unwrap()
                .execute(params![
                    path,
                    crate::video_semantic::key(),
                    if hit { &toward } else { &away }
                ])
                .unwrap();
            tx.prepare_cached("INSERT INTO video_index_state VALUES('r',?1,10,0,?2)")
                .unwrap()
                .execute(params![path, crate::video_semantic::key()])
                .unwrap();
        }
        tx.execute("INSERT INTO people VALUES('p','Ada Example')", [])
            .unwrap();
        tx.execute(
            "INSERT INTO person_faces VALUES(?1,'p')",
            [crate::ai_faces::face_key(&people_key, &face)],
        )
        .unwrap();
        tx.commit().unwrap();
        seed_versions(&db);
        let roots = ["r".to_owned()];
        for batch in [
            ocr_from(&db, &roots, &search::terms("harbour"), || false).unwrap(),
            people_from(&db, &roots, "ada", || false).unwrap(),
            video_semantic_from(&db, &roots, &[1.0; 512], || false).unwrap(),
        ] {
            assert!(!batch.truncated);
            assert_eq!(batch.evidence.len(), 1);
            assert_eq!(batch.evidence[0].path, format!("r/{last:06}"));
        }
        // A common word returns the first matches by path and says so.
        let batch = ocr_from(&db, &roots, &search::terms("street"), || false).unwrap();
        assert!(batch.truncated);
        assert_eq!(batch.evidence.len(), MAX_MATCHES);
        assert_eq!(batch.evidence[0].path, "r/000000");
        // An unfinished video pass stays hidden.
        db.execute("DELETE FROM video_index_state", []).unwrap();
        assert!(video_semantic_from(&db, &roots, &[1.0; 512], || false)
            .unwrap()
            .evidence
            .is_empty());
    }
    #[test]
    #[ignore = "generated rows in memory, prints timings only"]
    fn text_people_and_video_search_at_one_hundred_thousand() {
        let mut db = db();
        let people_key = format!(
            "sface-2021dec:{}:{}",
            crate::image_decode::POLICY,
            crate::ai_models::SUPPORTED_SFACE_SHA256
        );
        let words = ["street", "market", "garden", "ticket", "station", "museum"];
        let face = |i: usize| vector(1.0 + (i % 50_000) as f32, 128);
        let tx = db.transaction().unwrap();
        for i in 0..100_000usize {
            let path = format!("r/{i:06}");
            let text: Vec<_> = (0..30).map(|n| words[(i + n * 7) % words.len()]).collect();
            let text = format!("{} number{i}", text.join(" "));
            tx.prepare_cached(
                "INSERT INTO current_media.media(root,path,modified_unix) VALUES('r',?1,10)",
            )
            .unwrap()
            .execute([&path])
            .unwrap();
            tx.prepare_cached("INSERT INTO ocr_index VALUES('r',?1,10,?2,?3)")
                .unwrap()
                .execute(params![path, text, crate::ai_models::ocr_recognizer_key()])
                .unwrap();
            tx.prepare_cached("INSERT INTO face_embeddings VALUES('r',?1,10,?2,?3,128,0)")
                .unwrap()
                .execute(params![path, face(i), people_key])
                .unwrap();
            // 2,000 videos of 50 frames. Half of the frames point away.
            let video = format!("r/{:06}", i / 50);
            let frame = vector(if i % 2 == 0 { 1.0 } else { -1.0 }, 512);
            tx.prepare_cached("INSERT INTO video_frames VALUES('r',?1,10,0,?2,?3,?4)")
                .unwrap()
                .execute(params![
                    video,
                    crate::video_semantic::key(),
                    (i % 50) as f64,
                    frame
                ])
                .unwrap();
            if i % 50 == 0 {
                tx.prepare_cached("INSERT INTO video_index_state VALUES('r',?1,10,0,?2)")
                    .unwrap()
                    .execute(params![video, crate::video_semantic::key()])
                    .unwrap();
            }
        }
        tx.execute("INSERT INTO people VALUES('p','Ada Example')", [])
            .unwrap();
        tx.execute(
            "INSERT INTO person_faces VALUES(?1,'p')",
            [crate::ai_faces::face_key(&people_key, &face(7))],
        )
        .unwrap();
        tx.commit().unwrap();
        seed_versions(&db);
        let roots = ["r".to_owned()];
        let time = |label: &str, found: usize, run: &dyn Fn() -> Batch| {
            let mut times: Vec<_> = (0..5)
                .map(|_| {
                    let start = std::time::Instant::now();
                    assert_eq!(run().evidence.len(), found, "{label}");
                    start.elapsed()
                })
                .collect();
            times.sort();
            println!(
                "PROVIDER {label}: median {:?}, worst {:?}",
                times[2], times[4]
            );
        };
        let text = |word: &str| ocr_from(&db, &roots, &search::terms(word), || false).unwrap();
        time("rare text", 1, &|| text("number99999"));
        time("common text", MAX_MATCHES, &|| text("market"));
        let person = |name: &str| people_from(&db, &roots, name, || false).unwrap();
        time("named person", 2, &|| person("ada"));
        time("unknown person", 0, &|| person("nobody"));
        time("video", VIDEO_MATCHES * VIDEO_MOMENTS, &|| {
            video_semantic_from(&db, &roots, &[1.0; 512], || false).unwrap()
        });
    }
    #[test]
    fn stale_and_deleted_content_is_excluded_before_provider_limits() {
        let db = db();
        let key = crate::ai_models::ocr_recognizer_key();
        db.execute(
            "INSERT INTO ocr_index VALUES('r','deleted',10,'burger',?1)",
            [&key],
        )
        .unwrap();
        db.execute(
            "INSERT INTO ocr_index VALUES('r','changed',9,'burger',?1)",
            [&key],
        )
        .unwrap();
        db.execute(
            "INSERT INTO ocr_index VALUES('r','current',10,'burger',?1)",
            [&key],
        )
        .unwrap();
        db.execute_batch(
            "INSERT INTO current_media.media(root,path,modified_unix) VALUES('r','changed',10),('r','current',10);",
        )
        .unwrap();
        seed_versions(&db);
        let batch = ocr_from(&db, &["r".into()], &search::terms("burger"), || false).unwrap();
        assert_eq!(batch.evidence.len(), 1);
        assert_eq!(batch.evidence[0].path, "current");
    }
    #[test]
    fn source_identity_mismatch_and_legacy_results_are_not_searchable() {
        let db = db();
        let key = crate::ai_models::ocr_recognizer_key();
        db.execute(
            "INSERT INTO ocr_index VALUES('r','photo',10,'invoice',?1)",
            [&key],
        )
        .unwrap();
        db.execute("INSERT INTO current_media.media(root,path,modified_unix,source_version) VALUES('r','photo',10,'new-content')", []).unwrap();
        let roots = vec!["r".into()];
        let terms = search::terms("invoice");
        assert!(ocr_from(&db, &roots, &terms, || false)
            .unwrap()
            .evidence
            .is_empty());
        db.execute(
            "INSERT INTO ai_source_versions VALUES('r','photo','old-content')",
            [],
        )
        .unwrap();
        assert!(ocr_from(&db, &roots, &terms, || false)
            .unwrap()
            .evidence
            .is_empty());
        db.execute("UPDATE ai_source_versions SET version='new-content'", [])
            .unwrap();
        assert_eq!(
            ocr_from(&db, &roots, &terms, || false)
                .unwrap()
                .evidence
                .len(),
            1
        );
    }

    #[test]
    #[ignore = "opt-in native timing with 10,000 synthetic media rows"]
    fn profile_search_scope_and_provider_scans() {
        use std::{cell::Cell, time::Instant};

        let mut db = db();
        let roots = ["C:/ФОТО".to_owned(), "D:/Pictures".to_owned()];
        let people_key = format!(
            "sface-2021dec:{}:{}",
            crate::image_decode::POLICY,
            crate::ai_models::SUPPORTED_SFACE_SHA256
        );
        let face = vector(1.0, 128);
        let face_key = crate::ai_faces::face_key(&people_key, &face);
        let semantic = vector(1.0, 512);
        let tx = db.transaction().unwrap();
        tx.execute("INSERT INTO people VALUES('person','Profile Subject')", [])
            .unwrap();
        tx.execute("INSERT INTO person_faces VALUES(?1,'person')", [face_key])
            .unwrap();
        for i in 0..10_000 {
            let root = &roots[i / 5_000];
            let folder = i % 10;
            let subfolder = i / 10 % 10;
            let path = format!("{root}/folder{folder}/sub{subfolder}/{i:05}.jpg");
            tx.execute(
                "INSERT INTO current_media.media(root,path,modified_unix) VALUES(?1,?2,10)",
                params![root, path],
            )
            .unwrap();
            tx.execute(
                "INSERT INTO ocr_index VALUES(?1,?2,10,?3,?4)",
                params![
                    root,
                    path,
                    if folder == 0 {
                        "profile subject"
                    } else {
                        "ordinary caption"
                    },
                    crate::ai_models::ocr_recognizer_key()
                ],
            )
            .unwrap();
            if folder == 0 {
                tx.execute(
                    "INSERT INTO face_embeddings VALUES(?1,?2,10,?3,?4,128,0)",
                    params![root, path, face, people_key],
                )
                .unwrap();
                tx.execute(
                    "INSERT INTO semantic_embeddings VALUES(?1,?2,10,?3,?4,512)",
                    params![root, path, semantic, crate::ai_gemma::key()],
                )
                .unwrap();
            }
        }
        tx.commit().unwrap();
        seed_versions(&db);

        let terms = ["subject".into()];
        let query_vector = [1.0; 512];
        for (label, excluded, expected_visible, expected_matches) in [
            ("no exclusions", vec![], 10_000, 1_000),
            (
                "three exclusions",
                vec![
                    "c:/фото/folder0/sub0".into(),
                    "c:/фото/folder1".into(),
                    "d:/pictures/folder0/sub1".into(),
                ],
                9_400,
                900,
            ),
        ] {
            let mut samples = [Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()];
            let mut cancelled_scope_samples = Vec::new();
            for round in 0..=15 {
                let start = Instant::now();
                prepare_scope(&db, &excluded).unwrap();
                let scope = start.elapsed();
                let start = Instant::now();
                let ocr = ocr_from(&db, &roots, &terms, || false).unwrap();
                let ocr_time = start.elapsed();
                let start = Instant::now();
                let people = people_from(&db, &roots, "subject", || false).unwrap();
                let people_time = start.elapsed();
                let start = Instant::now();
                let matches = semantic_from(&db, &roots, &query_vector, || false).unwrap();
                let semantic_time = start.elapsed();
                let start = Instant::now();
                let polls = Cell::new(0);
                let cancelled = ocr_from(&db, &roots, &terms, || {
                    polls.set(polls.get() + 1);
                    polls.get() >= 100
                })
                .unwrap();
                let cancel_time = start.elapsed();
                assert!(cancelled.evidence.is_empty());
                assert_eq!(polls.get(), 100);
                let visible: usize = db
                    .query_row("SELECT COUNT(*) FROM visible_media", [], |row| row.get(0))
                    .unwrap();
                assert_eq!(visible, expected_visible);
                assert_eq!(ocr.evidence.len(), expected_matches);
                assert_eq!(people.evidence.len(), expected_matches);
                assert_eq!(matches.evidence.len(), 200);
                if !excluded.is_empty() {
                    let polls = Cell::new(0);
                    let start = Instant::now();
                    assert!(!prepare_scope_until(&db, &excluded, || {
                        polls.set(polls.get() + 1);
                        polls.get() >= 100
                    })
                    .unwrap());
                    if round != 0 {
                        cancelled_scope_samples.push(start.elapsed());
                    }
                    assert_eq!(polls.get(), 100);
                }
                if round != 0 {
                    for (sample, elapsed) in samples.iter_mut().zip([
                        scope,
                        ocr_time,
                        people_time,
                        semantic_time,
                        cancel_time,
                    ]) {
                        sample.push(elapsed);
                    }
                }
            }
            for (metric, sample) in [
                "scope",
                "OCR scan",
                "People scan",
                "semantic scan",
                "OCR cancelled at row 100",
            ]
            .into_iter()
            .zip(&mut samples)
            {
                sample.sort_unstable();
                println!("{label}: {metric} median {:?}", sample[sample.len() / 2]);
            }
            if !cancelled_scope_samples.is_empty() {
                cancelled_scope_samples.sort_unstable();
                println!(
                    "{label}: scope cancelled at poll 100 median {:?}",
                    cancelled_scope_samples[cancelled_scope_samples.len() / 2]
                );
            }
        }
    }

    #[test]
    fn current_index_attachment_handles_unicode_and_uri_characters_and_is_read_only() {
        let path = std::env::temp_dir().join(format!(
            "search index 世界 #%-{}.sqlite",
            crate::video_project::id()
        ));
        {
            let index = Connection::open(&path).unwrap();
            index.execute_batch("CREATE TABLE media(root TEXT,path TEXT,modified_unix INTEGER);INSERT INTO media VALUES('r','one',10);").unwrap();
        }
        let db = Connection::open_in_memory().unwrap();
        attach_current(&db, &path).unwrap();
        assert_eq!(
            db.query_row("SELECT count(*) FROM current_media.media", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert!(db.execute("DELETE FROM current_media.media", []).is_err());
        drop(db);
        std::fs::remove_file(path).unwrap();
    }
}
