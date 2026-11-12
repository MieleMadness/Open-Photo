use super::*;

struct Fixture {
    directory: std::path::PathBuf,
    root: String,
    path: String,
    version: String,
    db: Connection,
}
impl Fixture {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "openphoto-fenced-embedding-{}",
            crate::video_project::id()
        ));
        std::fs::create_dir(&directory).unwrap();
        let source = directory.join("synthetic.jpg");
        std::fs::write(&source, b"generated publication source").unwrap();
        let root = directory.to_string_lossy().into_owned();
        let path = source.to_string_lossy().into_owned();
        let version = crate::source_version::capture(&root, &path).unwrap();
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("PRAGMA foreign_keys=ON; CREATE TABLE model_keys(value TEXT PRIMARY KEY); INSERT INTO model_keys VALUES('model'); CREATE TABLE semantic_embeddings(root TEXT,path TEXT,modified_unix INTEGER,model_sha256 TEXT REFERENCES model_keys(value) DEFERRABLE INITIALLY DEFERRED,dimensions INTEGER,vector BLOB,PRIMARY KEY(root,path));").unwrap();
        crate::source_version::initialize(&db).unwrap();
        store_embedding(&db, &root, &path, 10, "model", &[1.; 512], &version).unwrap();
        Self {
            directory,
            root,
            path,
            version,
            db,
        }
    }
    fn candidate<'a>(&'a self, values: &'a [f32], model_key: &'a str) -> Embedding<'a> {
        Embedding {
            root: &self.root,
            path: &self.path,
            modified_unix: 10,
            model_key,
            values,
            version: &self.version,
        }
    }
    fn next_version(&self) -> String {
        std::fs::write(&self.path, b"generated next publication source").unwrap();
        crate::source_version::capture(&self.root, &self.path).unwrap()
    }
    fn assert_preserved(&self) {
        let blob: Vec<u8> = self
            .db
            .query_row("SELECT vector FROM semantic_embeddings", [], |r| r.get(0))
            .unwrap();
        assert_eq!(decode_f32(&blob).unwrap(), vec![1.; 512]);
        assert!(
            crate::source_version::matches(&self.db, &self.root, &self.path, &self.version)
                .unwrap()
        );
        assert_eq!(
            std::fs::read(&self.path).unwrap(),
            b"generated next publication source"
        );
        assert!(self.db.is_autocommit());
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_file(&self.path).unwrap();
        std::fs::remove_dir(&self.directory).unwrap();
    }
}

#[test]
fn invalidation_after_preparation_rolls_back_embedding_and_ledger() {
    let fixture = Fixture::new();
    let (fence, invalidate) = crate::ai_index::test_generation_fence();
    let values = [2.; 512];
    let version = fixture.next_version();
    let mut candidate = fixture.candidate(&values, "model");
    candidate.version = &version;
    let prepared = candidate.stage(&fixture.db).unwrap();
    invalidate();
    assert!(prepared.commit_if_current(&fence).unwrap().is_none());
    fixture.assert_preserved();
    assert!(
        !crate::source_version::matches(&fixture.db, &fixture.root, &fixture.path, &version)
            .unwrap()
    );
}

#[test]
fn current_generation_publishes_both_rows_atomically() {
    let fixture = Fixture::new();
    let (fence, _invalidate) = crate::ai_index::test_generation_fence();
    let values = [2.; 512];
    let version = fixture.next_version();
    let mut candidate = fixture.candidate(&values, "model");
    candidate.version = &version;
    assert_eq!(
        candidate
            .stage(&fixture.db)
            .unwrap()
            .commit_if_current(&fence)
            .unwrap(),
        Some(512)
    );
    let blob: Vec<u8> = fixture
        .db
        .query_row("SELECT vector FROM semantic_embeddings", [], |r| r.get(0))
        .unwrap();
    assert_eq!(decode_f32(&blob).unwrap(), values);
    assert!(
        crate::source_version::matches(&fixture.db, &fixture.root, &fixture.path, &version)
            .unwrap()
    );
    assert_eq!(
        std::fs::read(&fixture.path).unwrap(),
        b"generated next publication source"
    );
}

#[test]
fn failed_sqlite_commit_rolls_back_both_rows_and_releases_generation_lock() {
    let fixture = Fixture::new();
    let (fence, invalidate) = crate::ai_index::test_generation_fence();
    let values = [3.; 512];
    let version = fixture.next_version();
    let mut candidate = fixture.candidate(&values, "missing-key");
    candidate.version = &version;
    let prepared = candidate.stage(&fixture.db).unwrap();
    assert!(prepared.commit_if_current(&fence).is_err());
    fixture.assert_preserved();
    assert!(
        !crate::source_version::matches(&fixture.db, &fixture.root, &fixture.path, &version)
            .unwrap()
    );
    invalidate();
    assert!(fence.cancelled());
}

#[test]
fn changed_source_cannot_be_prepared_for_fenced_publication() {
    let fixture = Fixture::new();
    let before = std::fs::metadata(&fixture.path)
        .unwrap()
        .modified()
        .unwrap();
    std::fs::write(&fixture.path, b"replacement publication source").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&fixture.path)
        .unwrap()
        .set_times(std::fs::FileTimes::new().set_modified(before))
        .unwrap();
    assert!(fixture
        .candidate(&[2.; 512], "model")
        .stage(&fixture.db)
        .is_err());
    let blob: Vec<u8> = fixture
        .db
        .query_row("SELECT vector FROM semantic_embeddings", [], |r| r.get(0))
        .unwrap();
    assert_eq!(decode_f32(&blob).unwrap(), vec![1.; 512]);
    assert!(fixture.db.is_autocommit());
    assert_eq!(
        std::fs::read(&fixture.path).unwrap(),
        b"replacement publication source"
    );
}
