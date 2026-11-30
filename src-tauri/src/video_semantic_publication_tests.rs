use super::*;

struct Fixture {
    directory: PathBuf,
    root: String,
    path: String,
    modified: i64,
    bytes: u64,
    old_version: String,
    version: String,
    db: Connection,
}
impl Fixture {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "openphoto-video-publication-{}",
            crate::video_project::id()
        ));
        std::fs::create_dir(&directory).unwrap();
        let source = directory.join("synthetic.mp4");
        std::fs::write(&source, b"old generated video bytes").unwrap();
        let metadata = source.metadata().unwrap();
        let time = metadata.modified().unwrap();
        let modified = time
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        let bytes = metadata.len();
        let root = directory.to_string_lossy().into_owned();
        let path = source.to_string_lossy().into_owned();
        let old_version = crate::source_version::capture(&root, &path).unwrap();
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("PRAGMA foreign_keys=ON; CREATE TABLE allowed_models(model TEXT PRIMARY KEY); INSERT INTO allowed_models VALUES('old'),('new'); CREATE TABLE video_index_state(root TEXT,path TEXT,modified INTEGER,bytes INTEGER,model TEXT REFERENCES allowed_models(model) DEFERRABLE INITIALLY DEFERRED,PRIMARY KEY(root,path));").unwrap();
        initialize(&db).unwrap();
        db.execute(
            "INSERT INTO video_frames VALUES(?1,?2,?3,?4,'old',0,?5)",
            params![root, path, modified, bytes, vec![1u8; 2048]],
        )
        .unwrap();
        db.execute(
            "INSERT INTO video_index_state VALUES(?1,?2,?3,?4,'old')",
            params![root, path, modified, bytes],
        )
        .unwrap();
        crate::source_version::publish(&db, &root, &path, &old_version).unwrap();
        std::fs::write(&source, b"new generated video bytes").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&source)
            .unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(time))
            .unwrap();
        let version = crate::source_version::capture(&root, &path).unwrap();
        assert_ne!(old_version, version);
        db.execute(
            "INSERT INTO ai_staged_versions VALUES(?1,?2,?3)",
            params![root, path, version],
        )
        .unwrap();
        for index in 0..2 {
            let vector = (index == 0).then(|| vec![2u8; 2048]);
            db.execute(
                "INSERT INTO video_frame_work VALUES(?1,?2,?3,?4,'new',?5,?6,0,0,0,0,?7)",
                params![root, path, modified, bytes, index, f64::from(index), vector],
            )
            .unwrap();
        }
        Self {
            directory,
            root,
            path,
            modified,
            bytes,
            old_version,
            version,
            db,
        }
    }
    fn stage(&mut self) -> Result<PreparedVideoPublication<'_>, String> {
        VideoPublication {
            root: &self.root,
            path: &self.path,
            modified: self.modified,
            bytes: self.bytes,
            model: "new",
            version: &self.version,
        }
        .stage(&mut self.db)
    }
    fn prepare_replacement(&mut self) -> Result<PreparedVideoPublication<'_>, String> {
        VideoPublication {
            root: &self.root,
            path: &self.path,
            modified: self.modified,
            bytes: self.bytes,
            model: "new",
            version: "replacement-version",
        }
        .prepare_work(&mut self.db)
    }
    fn stage_frame(&mut self) -> Result<PreparedVideoPublication<'_>, String> {
        VideoPublication {
            root: &self.root,
            path: &self.path,
            modified: self.modified,
            bytes: self.bytes,
            model: "new",
            version: &self.version,
        }
        .stage_frame(&mut self.db, 2, 2., (0, [0; 3]), None)
    }
    fn assert_rolled_back(&self) {
        let rows: (i64, Vec<u8>) = self
            .db
            .query_row("SELECT COUNT(*),vector FROM video_frames", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(rows, (1, vec![1u8; 2048]));
        let model: String = self
            .db
            .query_row("SELECT model FROM video_index_state", [], |r| r.get(0))
            .unwrap();
        assert_eq!(model, "old");
        let work: i64 = self
            .db
            .query_row("SELECT COUNT(*) FROM video_frame_work", [], |r| r.get(0))
            .unwrap();
        assert_eq!(work, 2);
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
fn obsolete_video_publication_rolls_back_frames_state_ledger_and_staging_cleanup() {
    let mut fixture = Fixture::new();
    let (fence, invalidate) = crate::ai_index::test_generation_fence();
    let prepared = fixture.stage().unwrap();
    invalidate();
    assert!(!prepared.commit_if_current(&fence).unwrap());
    fixture.assert_rolled_back();
    assert_eq!(
        std::fs::read(&fixture.path).unwrap(),
        b"new generated video bytes"
    );
}

#[test]
fn busy_video_publication_rolls_back_instead_of_waiting() {
    let mut fixture = Fixture::new();
    let (fence, _invalidate) = crate::ai_index::test_generation_fence();
    let prepared = fixture.stage().unwrap();
    assert!(!fence
        .with_test_control_lock(|| prepared.commit_if_current(&fence))
        .unwrap());
    fixture.assert_rolled_back();
}

#[test]
fn current_video_publication_commits_frames_state_ledger_and_staging_cleanup_together() {
    let mut fixture = Fixture::new();
    let (fence, _invalidate) = crate::ai_index::test_generation_fence();
    assert!(fixture.stage().unwrap().commit_if_current(&fence).unwrap());
    let rows: (i64, Vec<u8>) = fixture
        .db
        .query_row("SELECT COUNT(*),vector FROM video_frames", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(rows, (1, vec![2u8; 2048]));
    let model: String = fixture
        .db
        .query_row("SELECT model FROM video_index_state", [], |r| r.get(0))
        .unwrap();
    assert_eq!(model, "new");
    let work: i64 = fixture
        .db
        .query_row("SELECT COUNT(*) FROM video_frame_work", [], |r| r.get(0))
        .unwrap();
    assert_eq!(work, 0);
    assert!(crate::source_version::matches(
        &fixture.db,
        &fixture.root,
        &fixture.path,
        &fixture.version
    )
    .unwrap());
    assert_eq!(
        std::fs::read(&fixture.path).unwrap(),
        b"new generated video bytes"
    );
}

#[test]
fn failed_video_commit_rolls_back_every_table_and_releases_control() {
    let mut fixture = Fixture::new();
    fixture
        .db
        .execute("DELETE FROM allowed_models WHERE model='new'", [])
        .unwrap();
    let (fence, invalidate) = crate::ai_index::test_generation_fence();
    assert!(fixture.stage().unwrap().commit_if_current(&fence).is_err());
    fixture.assert_rolled_back();
    invalidate();
    assert!(fence.cancelled());
}

#[test]
fn source_replacement_with_preserved_metadata_refuses_video_publication() {
    let mut fixture = Fixture::new();
    let time = std::fs::metadata(&fixture.path)
        .unwrap()
        .modified()
        .unwrap();
    std::fs::write(&fixture.path, b"bad generated video bytes").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&fixture.path)
        .unwrap()
        .set_times(std::fs::FileTimes::new().set_modified(time))
        .unwrap();
    assert!(fixture.stage().is_err());
    fixture.assert_rolled_back();
    assert_eq!(
        std::fs::read(&fixture.path).unwrap(),
        b"bad generated video bytes"
    );
}

#[test]
fn empty_representative_set_preserves_previous_video_publication() {
    let mut fixture = Fixture::new();
    fixture
        .db
        .execute("UPDATE video_frame_work SET vector=NULL", [])
        .unwrap();
    assert!(fixture.stage().err().unwrap().contains("No representative"));
    fixture.assert_rolled_back();
}

#[test]
fn obsolete_replacement_preserves_staged_frames_and_ledger() {
    let mut fixture = Fixture::new();
    let (fence, invalidate) = crate::ai_index::test_generation_fence();
    let replacement = fixture.prepare_replacement().unwrap();
    invalidate();
    assert!(!replacement.commit_if_current(&fence).unwrap());
    fixture.assert_rolled_back();
    let version: String = fixture
        .db
        .query_row("SELECT version FROM ai_staged_versions", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(version, fixture.version);
}

#[test]
fn staged_frame_rolls_back_when_generation_is_busy_and_can_retry() {
    let mut fixture = Fixture::new();
    let (fence, _) = crate::ai_index::test_generation_fence();
    let frame = fixture.stage_frame().unwrap();
    assert!(!fence
        .with_test_control_lock(|| frame.commit_if_current(&fence))
        .unwrap());
    fixture.assert_rolled_back();
    assert!(fixture
        .stage_frame()
        .unwrap()
        .commit_if_current(&fence)
        .unwrap());
    let work: i64 = fixture
        .db
        .query_row("SELECT COUNT(*) FROM video_frame_work", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(work, 3);
    let published: i64 = fixture
        .db
        .query_row(
            "SELECT COUNT(*) FROM video_frames WHERE model='new'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(published, 0);
}

#[test]
fn changed_staging_version_rejects_frame_and_final_commits() {
    let mut fixture = Fixture::new();
    let (fence, _) = crate::ai_index::test_generation_fence();
    assert!(fixture
        .prepare_replacement()
        .unwrap()
        .commit_if_current(&fence)
        .unwrap());
    assert!(fixture
        .stage_frame()
        .err()
        .unwrap()
        .contains("Video staging changed"));
    assert!(fixture
        .stage()
        .err()
        .unwrap()
        .contains("Video staging changed"));
    let work: i64 = fixture
        .db
        .query_row("SELECT COUNT(*) FROM video_frame_work", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(work, 0);
    assert!(crate::source_version::matches(
        &fixture.db,
        &fixture.root,
        &fixture.path,
        &fixture.old_version
    )
    .unwrap());
}
