//! Cleanup review against the real indexing schema and state, and the queue and
//! vector store as version `d4ddebc` reads and writes them. Generated files only.
use super::*;
use crate::{ai_embeddings as vectors, source_version};
use serde_json::Value;
use std::{cell::Cell, fs, path::PathBuf};

struct Fixture {
    folder: PathBuf,
    library: String,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}
impl Fixture {
    fn new() -> Self {
        let folder = std::env::temp_dir().join(format!(
            "openphoto-cleanup-indexing-{}",
            crate::video_project::id()
        ));
        fs::create_dir_all(folder.join("data")).unwrap();
        fs::create_dir(folder.join("library")).unwrap();
        let library = folder.join("library").to_string_lossy().into_owned();
        let settings = Connection::open(folder.join("data/user-data.sqlite")).unwrap();
        settings
            .execute_batch("CREATE TABLE user_data(key TEXT PRIMARY KEY,value TEXT NOT NULL)")
            .unwrap();
        settings
            .execute(
                "INSERT INTO user_data VALUES('openphoto.workspaces',?1)",
                [
                    serde_json::json!([{"id":"one","name":"Library","roots":[library]}])
                        .to_string(),
                ],
            )
            .unwrap();
        let f = Self { folder, library };
        f.write("photo.jpg", b"generated photo");
        f.open("media-index.sqlite").execute_batch("CREATE TABLE media(root TEXT NOT NULL,path TEXT NOT NULL,bytes INTEGER NOT NULL,modified_unix INTEGER NOT NULL,capture_local TEXT,live_asset_id TEXT,source_version TEXT,PRIMARY KEY(root,path))").unwrap();
        f.sync(&f.photos()).unwrap();
        f
    }
    fn open(&self, name: &str) -> Connection {
        let db = Connection::open(self.folder.join("data").join(name)).unwrap();
        db.busy_timeout(Duration::ZERO).unwrap();
        db
    }
    fn queue(&self) -> Connection {
        let db = self.open("ai-work.sqlite");
        initialize(&db).unwrap();
        db
    }
    fn vectors(&self) -> Connection {
        let db = self.open("ai-embeddings-gemma2.sqlite");
        vectors::initialize(&db).unwrap();
        db
    }
    fn path(&self, name: &str) -> String {
        PathBuf::from(&self.library)
            .join(name)
            .to_string_lossy()
            .into_owned()
    }
    fn write(&self, name: &str, bytes: &[u8]) {
        fs::write(self.path(name), bytes).unwrap();
    }
    fn version(&self, name: &str) -> String {
        source_version::capture(&self.library, &self.path(name)).unwrap()
    }
    /// What a folder scan returns, sorted by name and without image metadata.
    fn photos(&self) -> Vec<Media> {
        let mut names: Vec<String> = fs::read_dir(&self.library)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
            .iter()
            .map(|name| {
                let version = self.version(name);
                let part = |n| version.split(':').nth(n).unwrap();
                (
                    self.library.clone(),
                    self.path(name),
                    part(2).parse().unwrap(),
                    part(1).parse().unwrap(),
                    version.clone(),
                )
            })
            .collect()
    }
    /// The database part of a real Sync. Returns how many rows it wrote.
    fn sync(&self, photos: &[Media]) -> Result<u64, String> {
        let mut db = self.open("media-index.sqlite");
        let photos: Vec<crate::Photo> = photos
            .iter()
            .map(|(_, path, modified, bytes, version)| crate::Photo {
                path: path.clone(),
                name: String::new(),
                extension: "jpg".into(),
                bytes: *bytes,
                modified_unix: *modified as u64,
                source_version: Some(version.clone()),
                capture_local: None,
                live_asset_id: None,
            })
            .collect();
        let scan = crate::ScanResult {
            scanned_files: photos.len(),
            photos,
            truncated: false,
            incomplete: false,
            errors: vec![],
        };
        crate::index::reconcile_scan(&mut db, self.library.clone(), scan)?;
        Ok(db.total_changes())
    }
    /// Whether another connection is reading a snapshot of the saved library.
    fn library_is_read(&self) -> bool {
        self.open("media-index.sqlite")
            .execute_batch("BEGIN EXCLUSIVE; ROLLBACK")
            .is_err()
    }
    fn review(
        &self,
        name: &str,
        indexing: &AiIndexState,
        check: &dyn Fn() -> Result<(), String>,
    ) -> Result<Value, String> {
        let selection: Vec<crate::recycle_review::Selection> =
            serde_json::from_value(serde_json::json!([{
                "root": self.library,
                "path": self.path(name),
                "expected_source_version": self.version(name),
            }]))
            .unwrap();
        crate::recycle_review::review_when_idle(
            &self.folder.join("data"),
            "one",
            &selection,
            &crate::render_work::Work::default(),
            indexing,
            check,
        )
        .map(|report| serde_json::to_value(report).unwrap())
    }
    fn quiet_review(&self, name: &str) -> Value {
        self.review(name, &AiIndexState::default(), &|| Ok(()))
            .unwrap()
    }
}
/// Names and identifiers of the listed references of one kind.
fn references(report: &Value, kind: &str) -> Vec<(String, String)> {
    let mut found: Vec<_> = report["impact"]["items"][0]["references"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|reference| reference["kind"] == kind)
        .map(|reference| {
            let text = |name: &str| reference[name].as_str().unwrap().to_owned();
            (text("name"), text("id"))
        })
        .collect();
    found.sort();
    found
}
fn indexing(running: bool, enabled: bool, paused: bool) -> AiIndexState {
    AiIndexState(Arc::new(Mutex::new(Control {
        config: Some(Config {
            workspace: "one".into(),
            enabled,
            paused,
            device: "cpu".into(),
            engine: None,
        }),
        running,
        ..Default::default()
    })))
}
/// Unlike quick_check, this compares every index with its table.
fn whole(db: &Connection) -> String {
    db.query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap()
}

#[test]
fn skipped_work_is_listed_and_saved_pauses_are_not_file_references() {
    let f = Fixture::new();
    let mut db = f.queue();
    reconcile(&mut db, "one", &f.photos(), &[]).unwrap();
    assert_eq!(skip_unfinished(&db, "one").unwrap(), 3);
    let baseline = f.quiet_review("photo.jpg");
    assert_eq!(baseline["blocked"], false);
    let names: Vec<_> = references(&baseline, "ai_job")
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(
        names,
        [
            "Image search work — skipped",
            "People indexing work — skipped",
            "Text recognition work — skipped"
        ]
    );
    assert!(baseline["impact"]["limitations"]
        .as_array()
        .unwrap()
        .iter()
        .any(|note| note.as_str().unwrap().contains("Saved indexing pauses")));
    save_pause(&db, "one", true).unwrap();
    assert_eq!(f.quiet_review("photo.jpg"), baseline);
    // Another workspace is paused and resumed again and again during the review.
    let saved = Cell::new(0);
    let report = f
        .review("photo.jpg", &AiIndexState::default(), &|| {
            if save_pause(&db, "two", saved.get() % 2 == 0).is_ok() {
                saved.set(saved.get() + 1);
            }
            Ok(())
        })
        .unwrap();
    assert!(saved.get() > 1);
    assert_eq!(report, baseline);
    // Without the table, or with one of another shape, nothing else changes.
    for sql in [
        "DROP TABLE pauses",
        "CREATE TABLE pauses(other BLOB); INSERT INTO pauses VALUES(zeroblob(9))",
    ] {
        db.execute_batch(sql).unwrap();
        assert_eq!(f.quiet_review("photo.jpg"), baseline);
    }
}

#[test]
fn a_damaged_pause_table_blocks_the_whole_store() {
    let f = Fixture::new();
    let db = f.queue();
    save_pause(&db, "one", true).unwrap();
    let (page, size): (usize, usize) = db
        .query_row(
            "SELECT (SELECT rootpage FROM sqlite_schema WHERE name='pauses'),page_size FROM pragma_page_size",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    drop(db);
    assert_eq!(f.quiet_review("photo.jpg")["blocked"], false);
    let file = f.folder.join("data/ai-work.sqlite");
    let mut bytes = fs::read(&file).unwrap();
    bytes[(page - 1) * size..page * size].fill(0xff);
    fs::write(&file, bytes).unwrap();
    assert_eq!(
        f.quiet_review("photo.jpg")["blockers"][0]["code"],
        "ai_work_store_unreadable"
    );
}

#[test]
fn a_review_waits_for_every_worker_state_and_notices_a_run_in_between() {
    let f = Fixture::new();
    let run = |state: &AiIndexState| f.review("photo.jpg", state, &|| Ok(()));
    let preparing = indexing(true, true, false);
    preparing.0.lock().unwrap().preparing = true;
    for busy in [indexing(true, true, false), preparing] {
        assert!(run(&busy).unwrap_err().contains("Pause it in Settings"));
    }
    // Paused, cancelled or switched off, but the worker has not left yet.
    for (enabled, paused) in [(true, true), (false, false)] {
        let error = run(&indexing(true, enabled, paused)).unwrap_err();
        assert!(error.contains("still stopping"), "{error}");
    }
    let failed = indexing(false, true, false);
    failed.0.lock().unwrap().error = Some("Model missing".into());
    for idle in [
        indexing(false, true, true),
        indexing(false, true, false),
        indexing(false, false, false),
        failed,
    ] {
        run(&idle).unwrap();
    }

    // Resume and Pause while the review reads. At the end the worker is still
    // leaving, or it has already left.
    for left in [false, true] {
        let state = indexing(false, true, true);
        let checks = Cell::new(0);
        let error = f
            .review("photo.jpg", &state, &|| {
                checks.set(checks.get() + 1);
                if checks.get() == 5 {
                    let mut control = state.0.lock().unwrap();
                    control.generation += 2;
                    control.running = !left;
                }
                Ok(())
            })
            .unwrap_err();
        let expected = if left {
            "changed during cleanup review"
        } else {
            "still stopping"
        };
        assert!(error.contains(expected), "{error}");
    }
    // Pausing the active workspace also asks for a new review.
    let state = indexing(false, true, false);
    let stamp = state.idle_stamp().unwrap();
    apply_pause(&f.queue(), &state, "one", true).unwrap();
    assert!(state.recheck_idle(&stamp).is_err());
}

#[test]
fn a_sync_during_a_review_counts_only_when_it_changes_a_relevant_row() {
    let f = Fixture::new();
    f.write("other.jpg", b"another generated photo");
    f.sync(&f.photos()).unwrap();
    let idle = AiIndexState::default();
    let baseline = f.quiet_review("photo.jpg");

    // Nothing changed: it writes nothing, so it also works while the review
    // holds its read snapshot.
    let photos = f.photos();
    let (syncs, together) = (Cell::new(0), Cell::new(0));
    let report = f
        .review("photo.jpg", &idle, &|| {
            together.set(together.get() + usize::from(f.library_is_read()));
            assert_eq!(f.sync(&photos), Ok(0));
            syncs.set(syncs.get() + 1);
            Ok(())
        })
        .unwrap();
    assert!(syncs.get() > 10 && together.get() > 0);
    assert_eq!(report, baseline);

    // With changes it has to wait for the snapshot, so it lands after the
    // originals were read and before the last index check.
    let during = |photos: Vec<Media>| {
        let (started, waited, written) = (Cell::new(false), Cell::new(0), Cell::new(0));
        let result = f.review("photo.jpg", &idle, &|| {
            if !started.get() {
                started.set(f.library_is_read());
            }
            if started.get() && written.get() == 0 {
                match f.sync(&photos) {
                    Ok(rows) => written.set(rows),
                    Err(error) => {
                        assert!(error.contains("locked"), "{error}");
                        waited.set(waited.get() + 1);
                    }
                }
            }
            Ok(())
        });
        assert!(written.get() > 0 && waited.get() > 0);
        result
    };
    let mut unrelated = photos.clone();
    assert!(unrelated[0].1.ends_with("other.jpg"));
    unrelated[0].4 = unrelated[0].4.replace("source-v1:", "source-v1:9");
    assert_eq!(during(unrelated).unwrap(), baseline);
    f.sync(&photos).unwrap();
    // The selected file changed, and then left the library.
    let mut edited = photos.clone();
    edited[1].3 += 1;
    let changed = "media index changed";
    assert!(during(edited).unwrap_err().contains(changed));
    f.sync(&photos).unwrap();
    assert!(during(photos[..1].to_vec()).unwrap_err().contains(changed));
}

#[test]
fn a_reused_vector_is_listed_for_its_own_path_only() {
    let f = Fixture::new();
    let db = f.vectors();
    let key = model("semantic");
    let store = |name: &str, values: &[f32]| {
        let (path, version) = (f.path(name), f.version(name));
        vectors::store_embedding(&db, &f.library, &path, 10, &key, values, &version).unwrap();
    };
    let reuse = |name: &str| vectors::same_photo_vector(&db, &key, &f.version(name)).unwrap();
    store("photo.jpg", &[0.5; 512]);
    let cached = |name: &str| references(&f.quiet_review(name), "ai_cache");
    let original = cached("photo.jpg");
    assert_eq!(original.len(), 2, "one vector and one source version");

    fs::copy(f.path("photo.jpg"), f.path("copy.jpg")).unwrap();
    f.sync(&f.photos()).unwrap();
    assert!(cached("copy.jpg").is_empty(), "not indexed yet");
    store("copy.jpg", &reuse("copy.jpg").expect("the same bytes"));
    assert_eq!(cached("photo.jpg"), original);
    let copy = cached("copy.jpg");
    assert_eq!(copy.len(), 2);
    assert!(copy.iter().all(|reference| !original.contains(reference)));

    // The old path keeps its rows. They must not be listed for the new path.
    fs::rename(f.path("photo.jpg"), f.path("moved.jpg")).unwrap();
    f.sync(&f.photos()).unwrap();
    assert!(cached("moved.jpg").is_empty());
    store("moved.jpg", &reuse("moved.jpg").expect("the same bytes"));
    let moved = cached("moved.jpg");
    assert_eq!(moved.len(), 2);
    assert!(moved
        .iter()
        .all(|reference| !original.contains(reference) && !copy.contains(reference)));
    assert_eq!(cached("copy.jpg"), copy);
}

/// SQL of version `d4ddebc`, the last one without pauses, skipped files and the
/// two new indexes. Copied from its `ai_index.rs`, `ai_embeddings.rs`,
/// `source_version.rs` and `recycle_impact_ai_work.rs`.
mod older {
    use super::*;
    pub(super) fn initialize(db: &Connection) {
        db.execute_batch("CREATE TABLE IF NOT EXISTS jobs(workspace TEXT,root TEXT,path TEXT,modified INTEGER,bytes INTEGER,service TEXT,model TEXT,status TEXT NOT NULL DEFAULT 'pending',error TEXT,attempted INTEGER,PRIMARY KEY(workspace,root,path,service));
      CREATE TABLE IF NOT EXISTS exclusions(workspace TEXT,folder TEXT,PRIMARY KEY(workspace,folder));
      CREATE INDEX IF NOT EXISTS idx_ai_pending ON jobs(workspace,status,service);").unwrap();
        // It adds source_version only when the column is missing.
        db.prepare("SELECT source_version FROM jobs").unwrap();
    }
    pub(super) fn reconcile(db: &mut Connection, workspace: &str, media: &[Media]) {
        let tx = db.transaction().unwrap();
        tx.execute_batch("CREATE TEMP TABLE IF NOT EXISTS seen(root TEXT,path TEXT,PRIMARY KEY(root,path)); DELETE FROM seen;").unwrap();
        for (root, path, modified, bytes, version) in media {
            tx.execute(
                "INSERT OR IGNORE INTO seen VALUES(?1,?2)",
                params![root, path],
            )
            .unwrap();
            for service in ["semantic", "ocr", "people"] {
                tx.execute("INSERT INTO jobs(workspace,root,path,modified,bytes,service,model,status,source_version) VALUES(?1,?2,?3,?4,?5,?6,?7,'pending',?8) ON CONFLICT(workspace,root,path,service) DO UPDATE SET modified=excluded.modified,bytes=excluded.bytes,model=excluded.model,source_version=excluded.source_version,status='pending',error=NULL WHERE jobs.modified!=excluded.modified OR jobs.bytes!=excluded.bytes OR jobs.model!=excluded.model OR jobs.source_version!=excluded.source_version",params![workspace,root,path,modified,bytes,service,model(service),version]).unwrap();
            }
        }
        tx.execute("DELETE FROM jobs WHERE workspace=?1 AND NOT EXISTS(SELECT 1 FROM seen WHERE seen.root=jobs.root AND seen.path=jobs.path)",[workspace]).unwrap();
        tx.execute("UPDATE jobs SET status='pending' WHERE workspace=?1 AND status IN ('running','blocked')",[workspace]).unwrap();
        tx.commit().unwrap();
    }
    pub(super) fn next(db: &Connection, workspace: &str) -> Option<(String, String)> {
        db.query_row("SELECT root,path,modified,bytes,service,model,source_version FROM jobs WHERE workspace=?1 AND status='pending' ORDER BY CASE service WHEN 'semantic' THEN 0 WHEN 'ocr' THEN 1 ELSE 2 END,root,path LIMIT 1",[workspace],|r|Ok((r.get(1)?,r.get(4)?))).optional().unwrap()
    }
    pub(super) fn retry(db: &Connection, workspace: &str) -> usize {
        db.execute("UPDATE jobs SET status='pending',error=NULL WHERE workspace=?1 AND status IN ('failed','blocked') AND (?2 IS NULL OR path=?2)",params![workspace,None::<String>]).unwrap()
    }
    pub(super) fn finish(db: &Connection, workspace: &str, job: &(String, String)) {
        assert_eq!(db.execute("UPDATE jobs SET status='indexed',error=NULL,attempted=unixepoch() WHERE workspace=?1 AND path=?2 AND service=?3",params![workspace,job.0,job.1]).unwrap(),1);
    }
    /// Its cleanup review refuses any other status.
    pub(super) fn cleanup_accepts(db: &Connection) -> bool {
        db.query_row("SELECT NOT EXISTS(SELECT 1 FROM jobs WHERE status NOT IN ('pending','running','indexed','failed','blocked'))",[],|r|r.get(0)).unwrap()
    }
    pub(super) fn initialize_vectors(db: &Connection) {
        db.execute_batch("CREATE TABLE IF NOT EXISTS semantic_embeddings (root TEXT NOT NULL,path TEXT NOT NULL,modified_unix INTEGER NOT NULL,model_sha256 TEXT NOT NULL,dimensions INTEGER NOT NULL,vector BLOB NOT NULL,PRIMARY KEY(root, path));
            CREATE INDEX IF NOT EXISTS idx_semantic_model ON semantic_embeddings(model_sha256);
            CREATE TABLE IF NOT EXISTS ai_source_versions(root TEXT,path TEXT,version TEXT NOT NULL,PRIMARY KEY(root,path));
            CREATE TABLE IF NOT EXISTS ai_staged_versions(root TEXT,path TEXT,version TEXT NOT NULL,PRIMARY KEY(root,path));").unwrap();
    }
    pub(super) fn store(db: &Connection, item: &Media, key: &str, value: f32) {
        let tx = db.unchecked_transaction().unwrap();
        tx.execute("INSERT INTO semantic_embeddings(root,path,modified_unix,model_sha256,dimensions,vector) VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(root,path) DO UPDATE SET modified_unix=excluded.modified_unix,model_sha256=excluded.model_sha256,dimensions=excluded.dimensions,vector=excluded.vector",params![item.0,item.1,item.2,key,512,value.to_le_bytes().repeat(512)]).unwrap();
        tx.execute("INSERT INTO ai_source_versions VALUES(?1,?2,?3) ON CONFLICT(root,path) DO UPDATE SET version=excluded.version",params![item.0,item.1,item.4]).unwrap();
        tx.commit().unwrap();
    }
}

fn job_states(db: &Connection) -> Vec<(String, String, String)> {
    db.prepare("SELECT path,service,status FROM jobs ORDER BY path,service")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn the_queue_survives_an_older_version_and_the_way_back() {
    let f = Fixture::new();
    for name in ["a.jpg", "b.jpg", "c.jpg"] {
        f.write(name, name.as_bytes());
    }
    let mut db = f.queue();
    let photos = f.photos();
    // a: indexed. b: one failure, the rest indexed. c and photo: skipped.
    reconcile(&mut db, "one", &photos, &[]).unwrap();
    db.execute_batch("UPDATE jobs SET status='indexed' WHERE path LIKE '%a.jpg' OR path LIKE '%b.jpg';
        UPDATE jobs SET status='failed',error='Decode failed' WHERE path LIKE '%b.jpg' AND service='ocr'").unwrap();
    assert_eq!(skip_unfinished(&db, "one").unwrap(), 6);
    save_pause(&db, "one", true).unwrap();
    let left = job_states(&db);

    // The older version opens it. Nothing is lost or repeated, but skipped files
    // stay skipped: it cannot queue them, and its cleanup review refuses.
    older::initialize(&db);
    older::reconcile(&mut db, "one", &photos);
    assert_eq!(job_states(&db), left);
    assert_eq!(older::next(&db, "one"), None);
    assert!(!older::cleanup_accepts(&db));
    // It does not know the pause, so the workspace runs again.
    assert_eq!(older::retry(&db, "one"), 1);
    let retried = older::next(&db, "one").unwrap();
    assert_eq!(retried, (f.path("b.jpg"), "ocr".to_owned()));
    older::finish(&db, "one", &retried);
    // An edited skipped file and a new file are ordinary work for it.
    f.write("c.jpg", b"edited");
    f.write("new.jpg", b"new");
    let photos = f.photos();
    older::reconcile(&mut db, "one", &photos);
    let mut done = 0;
    while let Some(job) = older::next(&db, "one") {
        older::finish(&db, "one", &job);
        done += 1;
    }
    assert_eq!(done, 6);
    assert_eq!(whole(&db), "ok");

    // Back in this version: the pause and the skipped file are still there, no
    // finished file is queued again, and the indexes match the older writes.
    initialize(&db).unwrap();
    assert!(paused(&db, "one").unwrap());
    let before = (job_states(&db), db.total_changes());
    reconcile(&mut db, "one", &photos, &[]).unwrap();
    assert_eq!((job_states(&db), db.total_changes()), before);
    assert!(next(&db, "one").unwrap().is_none());
    assert_eq!(queue_skipped(&db, "one").unwrap(), 3);
    assert!(older::cleanup_accepts(&db));
    assert_eq!(next(&db, "one").unwrap().unwrap().path, f.path("photo.jpg"));
    assert_eq!(whole(&db), "ok");
}

#[test]
fn the_vector_store_survives_an_older_version_and_the_way_back() {
    let f = Fixture::new();
    let db = f.vectors();
    let key = model("semantic");
    let photo = f.photos().remove(0);
    older::store(&db, &photo, &key, 0.25);
    // The older version adds a file and replaces an edited one.
    older::initialize_vectors(&db);
    f.write("later.jpg", b"indexed by the older version");
    f.write("photo.jpg", b"edited later");
    let photos = f.photos();
    older::store(&db, &photos[0], &key, 0.5);
    older::store(&db, &photos[1], &key, 0.75);
    assert_eq!(whole(&db), "ok");

    vectors::initialize(&db).unwrap();
    let find = |version: &str| vectors::same_photo_vector(&db, &key, version).unwrap();
    assert_eq!(find(&photos[0].4), Some(vec![0.5; 512]));
    assert_eq!(find(&photos[1].4), Some(vec![0.75; 512]));
    assert_eq!(find(&photo.4), None, "the replaced bytes are gone");
    // A store that never had the index gets it without losing a row.
    db.execute_batch("DROP INDEX idx_ai_content").unwrap();
    vectors::initialize(&db).unwrap();
    assert_eq!(find(&photos[0].4), Some(vec![0.5; 512]));
    assert_eq!(whole(&db), "ok");
    f.sync(&photos).unwrap();
    assert_eq!(
        references(&f.quiet_review("later.jpg"), "ai_cache").len(),
        2
    );
}
