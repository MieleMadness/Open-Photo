use super::*;

fn region(text: &str) -> OcrRegion {
    OcrRegion {
        x: 1.,
        y: 2.,
        width: 30.,
        height: 10.,
        text: text.into(),
        confidence: 0.9,
    }
}
struct Fixture {
    directory: std::path::PathBuf,
    root: String,
    path: String,
    old_version: String,
    version: String,
    old_json: String,
    records: Vec<OcrRegion>,
    db: Connection,
}
impl Fixture {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "openphoto-ocr-publication-{}",
            crate::video_project::id()
        ));
        std::fs::create_dir(&directory).unwrap();
        let source = directory.join("synthetic.jpg");
        std::fs::write(&source, b"old OCR source").unwrap();
        let root = directory.to_string_lossy().into_owned();
        let path = source.to_string_lossy().into_owned();
        let old_version = crate::source_version::capture(&root, &path).unwrap();
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("PRAGMA foreign_keys=ON; CREATE TABLE recognizers(key TEXT PRIMARY KEY); INSERT INTO recognizers VALUES('old'),('new'); CREATE TABLE ocr_index(root TEXT,path TEXT,modified_unix INTEGER,detector_key TEXT,recognizer_key TEXT REFERENCES recognizers(key) DEFERRABLE INITIALLY DEFERRED,text TEXT,regions_json TEXT,PRIMARY KEY(root,path));").unwrap();
        crate::source_version::initialize(&db).unwrap();
        let old_records = [region("old recognized text")];
        store_result(
            &db,
            &root,
            &path,
            10,
            "old-detector",
            "old",
            &old_records,
            &old_version,
        )
        .unwrap();
        let old_json = serde_json::to_string(&old_records).unwrap();
        std::fs::write(&source, b"new OCR source").unwrap();
        let version = crate::source_version::capture(&root, &path).unwrap();
        assert_ne!(old_version, version);
        Self {
            directory,
            root,
            path,
            old_version,
            version,
            old_json,
            records: vec![region("new recognized text"), region("second line")],
            db,
        }
    }
    fn stage(&self) -> Result<PreparedOcrPublication<'_>, String> {
        OcrPublication {
            root: &self.root,
            path: &self.path,
            modified: 20,
            detector_key: "new-detector",
            recognizer_key: "new",
            regions: &self.records,
            version: &self.version,
        }
        .stage(&self.db)
    }
    fn assert_preserved(&self) {
        let row: (i64, String, String, String, String) = self
            .db
            .query_row(
                "SELECT modified_unix,detector_key,recognizer_key,text,regions_json FROM ocr_index",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .unwrap();
        assert_eq!(
            row,
            (
                10,
                "old-detector".into(),
                "old".into(),
                "old recognized text".into(),
                self.old_json.clone()
            )
        );
        assert!(crate::source_version::matches(
            &self.db,
            &self.root,
            &self.path,
            &self.old_version
        )
        .unwrap());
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
fn obsolete_ocr_publication_preserves_text_regions_models_and_source_ledger() {
    let fixture = Fixture::new();
    let (fence, invalidate) = crate::ai_index::test_generation_fence();
    let prepared = fixture.stage().unwrap();
    invalidate();
    assert!(!prepared.commit_if_current(&fence).unwrap());
    fixture.assert_preserved();
    assert_eq!(std::fs::read(&fixture.path).unwrap(), b"new OCR source");
}

#[test]
fn busy_ocr_publication_rolls_back_for_retry() {
    let fixture = Fixture::new();
    let (fence, _invalidate) = crate::ai_index::test_generation_fence();
    let prepared = fixture.stage().unwrap();
    assert!(!fence
        .with_test_control_lock(|| prepared.commit_if_current(&fence))
        .unwrap());
    fixture.assert_preserved();
}

#[test]
fn current_ocr_publication_commits_text_regions_models_and_ledger_atomically() {
    let fixture = Fixture::new();
    let (fence, _invalidate) = crate::ai_index::test_generation_fence();
    assert!(fixture.stage().unwrap().commit_if_current(&fence).unwrap());
    let row: (i64, String, String, String, String) = fixture
        .db
        .query_row(
            "SELECT modified_unix,detector_key,recognizer_key,text,regions_json FROM ocr_index",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .unwrap();
    assert_eq!(
        row,
        (
            20,
            "new-detector".into(),
            "new".into(),
            "new recognized text\nsecond line".into(),
            serde_json::to_string(&fixture.records).unwrap()
        )
    );
    assert!(crate::source_version::matches(
        &fixture.db,
        &fixture.root,
        &fixture.path,
        &fixture.version
    )
    .unwrap());
    assert_eq!(std::fs::read(&fixture.path).unwrap(), b"new OCR source");
}

#[test]
fn failed_ocr_commit_rolls_back_and_releases_generation_control() {
    let fixture = Fixture::new();
    fixture
        .db
        .execute("DELETE FROM recognizers WHERE key='new'", [])
        .unwrap();
    let (fence, invalidate) = crate::ai_index::test_generation_fence();
    assert!(fixture.stage().unwrap().commit_if_current(&fence).is_err());
    fixture.assert_preserved();
    invalidate();
    assert!(fence.cancelled());
}

#[test]
fn same_size_and_timestamp_source_replacement_refuses_ocr_publication() {
    let fixture = Fixture::new();
    let time = std::fs::metadata(&fixture.path)
        .unwrap()
        .modified()
        .unwrap();
    std::fs::write(&fixture.path, b"bad OCR source").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&fixture.path)
        .unwrap()
        .set_times(std::fs::FileTimes::new().set_modified(time))
        .unwrap();
    assert!(fixture.stage().is_err());
    fixture.assert_preserved();
    assert_eq!(std::fs::read(&fixture.path).unwrap(), b"bad OCR source");
}

#[test]
fn valid_empty_ocr_result_replaces_old_text_and_advances_source_version() {
    let mut fixture = Fixture::new();
    fixture.records.clear();
    let (fence, _invalidate) = crate::ai_index::test_generation_fence();
    assert!(fixture.stage().unwrap().commit_if_current(&fence).unwrap());
    let row: (String, String) = fixture
        .db
        .query_row("SELECT text,regions_json FROM ocr_index", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(row, (String::new(), "[]".into()));
    assert!(crate::source_version::matches(
        &fixture.db,
        &fixture.root,
        &fixture.path,
        &fixture.version
    )
    .unwrap());
}
