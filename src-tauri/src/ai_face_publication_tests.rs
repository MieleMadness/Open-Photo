use super::*;

pub(super) fn probe_reviewed_reindex(
    root: &Path,
    path: &Path,
    embedder_key: &str,
    rgb: &RgbImage,
    embedder: &mut Session,
    retained: &[&FaceDetection],
    recovered: &[&FaceDetection],
) -> Result<usize, String> {
    let mut embed_faces = |detections: &[&FaceDetection]| -> Result<Vec<_>, String> {
        detections
            .iter()
            .map(|&detection| {
                Ok(FaceRecord {
                    detection: detection.clone(),
                    embedding: face_embedding(embedder, &aligned_crop(rgb, detection)?)?,
                })
            })
            .collect()
    };
    let original = embed_faces(retained)?;
    let mut next = embed_faces(retained)?;
    next.extend(embed_faces(recovered)?);
    let groups = reindexed_groups(root, path, embedder_key, &original, &next)?;
    for index in 0..original.len() {
        let person = format!("reviewed-{index}");
        assert!(
            groups.iter().any(|group| {
                group.id == person
                    && group.name == person
                    && group.members.len() == 1
                    && group.members[0].face.face_index == index
            }),
            "Reviewed identity changed at face {index} in {path:?}"
        );
    }
    Ok(original.len())
}

pub(super) fn reindexed_groups(
    root: &Path,
    path: &Path,
    embedder_key: &str,
    original: &[FaceRecord],
    next: &[FaceRecord],
) -> Result<Vec<WorkingGroup>, String> {
    let root = root.to_str().ok_or("Invalid fixture root")?;
    let modified = modified_unix(path)?;
    let path = path.to_str().ok_or("Invalid fixture path")?;
    let version = crate::source_version::capture(root, path)?;
    let mut db = Connection::open_in_memory().map_err(|e| e.to_string())?;
    initialize_database(&db)?;
    db.execute_batch(
        "CREATE TEMP TABLE visible_media(root TEXT,path TEXT,modified_unix INTEGER,source_version TEXT)",
    )
    .map_err(|e| e.to_string())?;
    db.execute(
        "INSERT INTO visible_media VALUES(?1,?2,?3,?4)",
        params![root, path, modified, version],
    )
    .map_err(|e| e.to_string())?;

    store_faces(
        &mut db,
        root,
        path,
        modified,
        "320",
        embedder_key,
        original,
        &version,
    )?;
    let reviewed: Vec<_> = (0..original.len())
        .map(|i| format!("reviewed-{i}"))
        .collect();
    for (record, person) in original.iter().zip(&reviewed) {
        db.execute("INSERT INTO people VALUES(?1,?1)", [person])
            .map_err(|e| e.to_string())?;
        let key = face_key(embedder_key, &encode_f32(&record.embedding));
        db.execute(
            "INSERT INTO person_faces VALUES(?1,?2)",
            params![key, person],
        )
        .map_err(|e| e.to_string())?;
    }
    store_faces(
        &mut db,
        root,
        path,
        modified,
        "320-with-recovery",
        embedder_key,
        next,
        &version,
    )?;
    let (tx, groups) = stage_people_groups(
        &mut db,
        embedder_key,
        &[root.into()],
        None,
        &[],
        &Default::default(),
    )?;
    assert_eq!(
        groups
            .iter()
            .map(|group| group.members.len())
            .sum::<usize>(),
        original.len().max(next.len())
    );
    tx.commit().map_err(|e| e.to_string())?;
    Ok(groups)
}

// Replace the complete, named set with the other mode's ordinary scan.
// Return saved geometry in original name order so the checker can verify
// identity against the independent labels even if score order changed.
pub(super) fn refreshed_boxes(
    root: &Path,
    path: &Path,
    original: &[FaceRecord],
    baseline: &[FaceRecord],
) -> Vec<[f32; 4]> {
    let groups = reindexed_groups(root, path, "paired-sface", original, baseline).unwrap();
    assert_eq!(groups.len(), original.len());
    (0..original.len())
        .map(|i| {
            let name = format!("reviewed-{i}");
            let group = groups
                .iter()
                .find(|g| g.id == name && g.name == name)
                .unwrap_or_else(|| panic!("Lost {name} on refresh of {path:?}"));
            assert_eq!(group.members.len(), 1);
            let f = &group.members[0].face;
            [f.x, f.y, f.width, f.height]
        })
        .collect()
}

pub(super) fn probe_group_append(
    root: &Path,
    path: &Path,
    embedder_key: &str,
    rgb: &RgbImage,
    embedder: &mut Session,
    existing: &[FaceDetection],
    additions: &[FaceRecord],
) -> Result<usize, String> {
    let root = root.to_str().unwrap();
    let modified = modified_unix(path)?;
    let path = path.to_str().unwrap();
    let version = crate::source_version::capture(root, path)?;
    let mut db = Connection::open_in_memory().unwrap();
    initialize_database(&db)?;
    let mut original = Vec::new();
    for detection in existing {
        original.push(FaceRecord {
            detection: detection.clone(),
            embedding: face_embedding(embedder, &aligned_crop(rgb, detection)?)?,
        });
    }
    store_faces(
        &mut db,
        root,
        path,
        modified,
        "current",
        embedder_key,
        &original,
        &version,
    )?;
    for (index, record) in original.iter().enumerate() {
        let key = face_key(embedder_key, &encode_f32(&record.embedding));
        let person = format!("reviewed-{index}");
        db.execute("INSERT INTO people VALUES(?1,?1)", [&person])
            .unwrap();
        db.execute(
            "INSERT INTO person_faces VALUES(?1,?2)",
            params![key, person],
        )
        .unwrap();
    }
    let before = saved_detections(&db, root, path, existing.len())?;
    let update = FacePublication {
        root,
        path,
        modified,
        detector_key: "current",
        embedder_key,
        faces: additions,
        version: &version,
    };
    update.stage_rescan(&mut db, &before)?.unwrap().commit()?;
    assert!(update.stage_rescan(&mut db, &before)?.is_none());
    let count = original.len() + additions.len();
    let saved = saved_detections(&db, root, path, count)?;
    assert!(saved.starts_with(existing));
    assert_eq!(
        current_face_count(&db, root, path, modified, "current", embedder_key, &version)?,
        Some(count)
    );
    for (index, record) in original.iter().enumerate() {
        let bytes: Vec<u8> = db
            .query_row(
                "SELECT vector FROM face_embeddings WHERE face_index=?1",
                [index],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(bytes, encode_f32(&record.embedding));
        let person = format!("reviewed-{index}");
        assert_eq!(
            person_for_face(&db, &face_key(embedder_key, &bytes))?,
            Some((person.clone(), person))
        );
    }
    Ok(original.len())
}

fn face(index: usize) -> FaceRecord {
    let mut embedding = vec![0.; 128];
    embedding[index] = 1.;
    FaceRecord {
        detection: FaceDetection {
            x: 10. + index as f32,
            y: 5.,
            width: 15.,
            height: 20.,
            score: 0.9,
            landmarks: [index as f32; 10],
        },
        embedding,
    }
}
#[test]
fn refresh_keeps_named_rescan_locations_on_unchanged_photo() {
    for partial in [false, true] {
        let mut f = Fixture::new();
        let mut base = Vec::new();
        if partial {
            let mut other = face(1);
            other.detection.x = 100.;
            base.push(other);
        }
        let publication = FacePublication {
            root: &f.root,
            path: &f.path,
            version: &f.version,
            modified: 20,
            detector_key: "initial",
            embedder_key: "old",
            faces: &base,
        };
        publication.stage(&mut f.db).unwrap().commit().unwrap();
        let before = saved_detections(&f.db, &f.root, &f.path, base.len()).unwrap();
        let added = [face(0)];
        FacePublication {
            faces: &added,
            ..publication
        }
        .stage_rescan(&mut f.db, &before)
        .unwrap()
        .unwrap()
        .commit()
        .unwrap();
        let refresh = FacePublication {
            detector_key: "updated",
            ..publication
        };
        let snapshot = embedding_snapshot(&f.db);
        drop(refresh.stage(&mut f.db).unwrap());
        assert_eq!(snapshot, embedding_snapshot(&f.db));
        let prepared = refresh.stage(&mut f.db).unwrap();
        assert_eq!(prepared.existing_faces, 1);
        prepared.commit().unwrap();
        let count =
            current_face_count(&f.db, &f.root, &f.path, 20, "updated", "old", &f.version).unwrap();
        assert_eq!(count, Some(base.len() + 1));
        let saved = saved_detections(&f.db, &f.root, &f.path, base.len() + 1).unwrap();
        assert!(saved.starts_with(&before));
        assert!(saved[base.len()] == added[0].detection);
        let vector: Vec<u8> =
            f.db.query_row(
                "SELECT vector FROM face_embeddings WHERE face_index=?1",
                [base.len()],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(face_key("old", &vector), f.reviewed_key);
    }
}

#[test]
fn refresh_excludes_unnamed_stale_ambiguous_or_invalid_locations() {
    let f = Fixture::new();
    let kept = |faces: &[FaceRecord], version: &str, model: &str| {
        FacePublication {
            root: &f.root,
            path: &f.path,
            modified: 10,
            detector_key: "next",
            embedder_key: model,
            faces,
            version,
        }
        .refresh_plan(&f.db)
        .unwrap()
        .retained
        .len()
    };
    let missing = || kept(&[], &f.old_version, "old");
    assert_eq!(missing(), 1);
    assert_eq!(kept(&[], &f.version, "old"), 0);
    assert_eq!(kept(&[], &f.old_version, "new"), 0);
    let mut moved = face(0);
    moved.detection.x = 100.;
    assert_eq!(kept(std::slice::from_ref(&moved), &f.old_version, "old"), 0);
    moved.embedding[1] = 0.0001;
    assert_eq!(kept(&[moved], &f.old_version, "old"), 0);
    assert_eq!(kept(&[face(1)], &f.old_version, "old"), 0);
    let full: Vec<_> = (0..MAX_DETECTIONS).map(|_| face(42)).collect();
    assert_eq!(kept(&full, &f.old_version, "old"), 0);
    for sql in [
        "UPDATE people SET name=' '",
        "UPDATE face_index_state SET faces=2",
        "UPDATE face_embeddings SET face_index=5",
        "UPDATE face_embeddings SET width=-1",
        "UPDATE face_embeddings SET score=2",
        "UPDATE face_embeddings SET landmarks=zeroblob(10)",
        "UPDATE face_embeddings SET detector_key='different'",
    ] {
        f.db.execute_batch("SAVEPOINT invalid").unwrap();
        f.db.execute(sql, []).unwrap();
        assert_eq!(missing(), 0, "{sql}");
        f.db.execute_batch("ROLLBACK TO invalid; RELEASE invalid")
            .unwrap();
    }
}

#[test]
fn reindex_keeps_reviewed_name_across_numerical_drift() {
    let fixture = Fixture::new();
    let mut new = face(0);
    new.embedding[1] = 0.000001;
    new.detection.landmarks[0] += 0.0001;
    let groups = reindexed_groups(
        Path::new(&fixture.root),
        Path::new(&fixture.path),
        "model",
        &[face(0)],
        &[new],
    )
    .unwrap();
    assert_eq!(groups[0].name, "reviewed-0");
}

#[test]
fn reindex_preserves_small_crop_rounding_only_with_precise_geometry() {
    let fixture = Fixture::new();
    let retained = |next: FaceRecord| {
        let groups = reindexed_groups(
            Path::new(&fixture.root),
            Path::new(&fixture.path),
            "model",
            &[face(0)],
            &[next],
        )
        .unwrap();
        groups.iter().any(|group| group.id == "reviewed-0")
    };
    let drift = || {
        let mut item = face(0);
        item.embedding[1] = 0.000295;
        item.detection.landmarks[0] += 0.0001221;
        item
    };
    let mut distributed = drift();
    distributed.embedding[2..].fill(0.00012);
    assert!(retained(distributed));
    let mut distributed = drift();
    distributed.embedding[2..].fill(0.000125);
    assert!(!retained(distributed));
    let mut shifted = drift();
    shifted.detection.x += 0.0001;
    assert!(!retained(shifted));
    let mut changed = drift();
    changed.detection.landmarks[2] += 0.002;
    assert!(!retained(changed));
    let mut outlier = drift();
    outlier.embedding[1] = 0.0005;
    assert!(!retained(outlier));
    let mut widespread = face(0);
    widespread.embedding[1..].fill(0.00015);
    assert!(!retained(widespread));
}

#[test]
fn reindex_matches_by_location_instead_of_score_order() {
    let fixture = Fixture::new();
    let mut one = face(1);
    one.embedding[4] = 0.00015;
    let mut zero = face(0);
    zero.embedding[4] = -0.00015;
    let groups = reindexed_groups(
        Path::new(&fixture.root),
        Path::new(&fixture.path),
        "model",
        &[face(0), face(1)],
        &[one, zero],
    )
    .unwrap();
    for index in 0..2 {
        let group = groups
            .iter()
            .find(|g| g.id == format!("reviewed-{index}"))
            .unwrap();
        assert_eq!(group.members[0].face.face_index, 1 - index);
    }
}

#[test]
fn reindex_rejects_ambiguous_or_changed_evidence() {
    let fixture = Fixture::new();
    let check = |db: &Connection, faces: &[FaceRecord], version: &str, model: &str| {
        FacePublication {
            root: &fixture.root,
            path: &fixture.path,
            modified: 10,
            detector_key: "next",
            embedder_key: model,
            faces,
            version,
        }
        .refresh_plan(db)
        .unwrap()
        .linked
    };
    let mut candidate = face(0);
    candidate.embedding[1] = 0.00001;
    let records = std::slice::from_ref(&candidate);
    assert_eq!(
        check(&fixture.db, records, &fixture.old_version, "old").len(),
        1
    );
    assert!(check(&fixture.db, records, &fixture.version, "old").is_empty());
    assert!(check(&fixture.db, records, &fixture.old_version, "new").is_empty());
    let mut moved = face(0);
    moved.detection.x += 1.0;
    moved.embedding[1] = 0.00001;
    assert!(check(&fixture.db, &[moved], &fixture.old_version, "old").is_empty());
    let mut changed = face(0);
    changed.embedding[1] = 0.01;
    assert!(check(&fixture.db, &[changed], &fixture.old_version, "old").is_empty());
    let mut duplicate = face(0);
    duplicate.embedding[2] = 0.00001;
    let incoming = face_key("old", &encode_f32(&candidate.embedding));
    assert!(check(
        &fixture.db,
        &[candidate, duplicate],
        &fixture.old_version,
        "old"
    )
    .is_empty());
    fixture
        .db
        .execute("INSERT INTO people VALUES('other','Other')", [])
        .unwrap();
    fixture
        .db
        .execute("INSERT INTO person_faces VALUES(?1,'other')", [incoming])
        .unwrap();
    let mut assigned = face(0);
    assigned.embedding[1] = 0.00001;
    assert!(check(&fixture.db, &[assigned], &fixture.old_version, "old").is_empty());
}

fn embedding_snapshot(db: &Connection) -> String {
    db.query_row("SELECT json_group_array(json_array(face_index,modified_unix,detector_key,embedder_key,x,y,width,height,score,hex(landmarks),dimensions,hex(vector))) FROM (SELECT * FROM face_embeddings ORDER BY root,path,face_index)",[],|r|r.get(0)).unwrap()
}
struct Fixture {
    directory: std::path::PathBuf,
    root: String,
    path: String,
    old_version: String,
    version: String,
    old_embeddings: String,
    reviewed_key: String,
    records: Vec<FaceRecord>,
    db: Connection,
}
impl Fixture {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "openphoto-people-publication-{}",
            crate::video_project::id()
        ));
        std::fs::create_dir(&directory).unwrap();
        let source = directory.join("synthetic.jpg");
        std::fs::write(&source, b"old face source").unwrap();
        let root = directory.to_string_lossy().into_owned();
        let path = source.to_string_lossy().into_owned();
        let old_version = crate::source_version::capture(&root, &path).unwrap();
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch("PRAGMA foreign_keys=ON; CREATE TABLE models(key TEXT PRIMARY KEY); INSERT INTO models VALUES('old'),('new'); CREATE TABLE face_index_state(root TEXT,path TEXT,modified_unix INTEGER,detector_key TEXT,embedder_key TEXT REFERENCES models(key) DEFERRABLE INITIALLY DEFERRED,faces INTEGER,PRIMARY KEY(root,path)); CREATE TABLE face_embeddings(root TEXT,path TEXT,face_index INTEGER,modified_unix INTEGER,detector_key TEXT,embedder_key TEXT,x REAL,y REAL,width REAL,height REAL,score REAL,landmarks BLOB,dimensions INTEGER,vector BLOB,PRIMARY KEY(root,path,face_index)); CREATE TABLE people(id TEXT PRIMARY KEY,name TEXT NOT NULL DEFAULT ''); CREATE TABLE person_faces(face_key TEXT PRIMARY KEY,person_id TEXT REFERENCES people(id)); INSERT INTO people VALUES('reviewed-id','Reviewed 世界');").unwrap();
        crate::source_version::initialize(&db).unwrap();
        let old_records = [face(0)];
        store_faces(
            &mut db,
            &root,
            &path,
            10,
            "old-detector",
            "old",
            &old_records,
            &old_version,
        )
        .unwrap();
        let reviewed_key = face_key("old", &encode_f32(&old_records[0].embedding));
        db.execute(
            "INSERT INTO person_faces VALUES(?1,'reviewed-id')",
            [&reviewed_key],
        )
        .unwrap();
        let old_embeddings = embedding_snapshot(&db);
        std::fs::write(&source, b"new face source").unwrap();
        let version = crate::source_version::capture(&root, &path).unwrap();
        assert_ne!(old_version, version);
        Self {
            directory,
            root,
            path,
            old_version,
            version,
            old_embeddings,
            reviewed_key,
            records: vec![face(1), face(2)],
            db,
        }
    }
    fn stage(&mut self) -> Result<PreparedFacePublication<'_>, String> {
        FacePublication {
            root: &self.root,
            path: &self.path,
            modified: 20,
            detector_key: "new-detector",
            embedder_key: "new",
            faces: &self.records,
            version: &self.version,
        }
        .stage(&mut self.db)
    }
    fn show_new_source(&self) {
        self.db
            .execute_batch("CREATE TEMP TABLE visible_media(root TEXT,path TEXT,modified_unix INTEGER,source_version TEXT)")
            .unwrap();
        self.db
            .execute(
                "INSERT INTO visible_media VALUES(?1,?2,20,?3)",
                params![self.root, self.path, self.version],
            )
            .unwrap();
    }
    fn assert_reviewed_identity_preserved(&self) {
        assert_eq!(
            person_for_face(&self.db, &self.reviewed_key).unwrap(),
            Some(("reviewed-id".into(), "Reviewed 世界".into()))
        );
        let people: i64 = self
            .db
            .query_row("SELECT COUNT(*) FROM people", [], |r| r.get(0))
            .unwrap();
        let assignments: i64 = self
            .db
            .query_row("SELECT COUNT(*) FROM person_faces", [], |r| r.get(0))
            .unwrap();
        assert_eq!((people, assignments), (1, 1));
    }
    fn assert_preserved(&self) {
        assert_eq!(embedding_snapshot(&self.db), self.old_embeddings);
        let state: (i64, String, String, i64) = self
            .db
            .query_row(
                "SELECT modified_unix,detector_key,embedder_key,faces FROM face_index_state",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(state, (10, "old-detector".into(), "old".into(), 1));
        assert!(crate::source_version::matches(
            &self.db,
            &self.root,
            &self.path,
            &self.old_version
        )
        .unwrap());
        assert!(self.db.is_autocommit());
        self.assert_reviewed_identity_preserved();
    }
}

#[test]
fn empty_rescan_only_replaces_a_current_zero_face_result() {
    let mut fixture = Fixture::new();
    let update = FacePublication {
        root: &fixture.root,
        path: &fixture.path,
        modified: 20,
        detector_key: "new-detector",
        embedder_key: "new",
        faces: &fixture.records,
        version: &fixture.version,
    };
    assert!(update.stage_rescan(&mut fixture.db, &[]).unwrap().is_none());
    fixture.assert_preserved();
    store_faces(
        &mut fixture.db,
        &fixture.root,
        &fixture.path,
        20,
        "new-detector",
        "new",
        &[],
        &fixture.version,
    )
    .unwrap();
    update
        .stage_rescan(&mut fixture.db, &[])
        .unwrap()
        .unwrap()
        .commit()
        .unwrap();
    assert!(update.stage_rescan(&mut fixture.db, &[]).unwrap().is_none());
    assert_eq!(
        current_face_count(
            &fixture.db,
            &fixture.root,
            &fixture.path,
            20,
            "new-detector",
            "new",
            &fixture.version,
        )
        .unwrap(),
        Some(fixture.records.len()),
    );
    fixture.assert_reviewed_identity_preserved();
    assert_eq!(std::fs::read(&fixture.path).unwrap(), b"new face source");
}
impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_file(&self.path).unwrap();
        std::fs::remove_dir(&self.directory).unwrap();
    }
}

#[test]
fn staged_grouping_preserves_reviewed_identity_and_keeps_new_links_transactional() {
    let mut fixture = Fixture::new();
    store_faces(
        &mut fixture.db,
        &fixture.root,
        &fixture.path,
        20,
        "old-detector",
        "old",
        &[face(0), face(1)],
        &fixture.version,
    )
    .unwrap();
    fixture.show_new_source();

    let (tx, groups) = stage_people_groups(
        &mut fixture.db,
        "old",
        std::slice::from_ref(&fixture.root),
        None,
        &[],
        &Default::default(),
    )
    .unwrap();
    assert_eq!(groups.len(), 2);
    assert!(groups
        .iter()
        .any(|group| group.id == "reviewed-id" && group.name == "Reviewed 世界"));
    let links: i64 = tx
        .query_row("SELECT COUNT(*) FROM person_faces", [], |row| row.get(0))
        .unwrap();
    assert_eq!(links, 2);
    tx.rollback().unwrap();
    fixture.assert_reviewed_identity_preserved();
}

#[test]
fn ambiguous_face_gets_a_separate_group_and_reviewed_link_survives() {
    let mut fixture = Fixture::new();
    let mut ambiguous = face(3);
    ambiguous.embedding[3] = 0.;
    ambiguous.embedding[1] = 0.8;
    ambiguous.embedding[2] = 0.6;
    let ambiguous_key = face_key("old", &encode_f32(&ambiguous.embedding));
    let mut reviewed_competition = face(4);
    reviewed_competition.embedding[4] = 0.;
    reviewed_competition.embedding[0] = 0.8;
    reviewed_competition.embedding[2] = 0.6;
    store_faces(
        &mut fixture.db,
        &fixture.root,
        &fixture.path,
        20,
        "old-detector",
        "old",
        &[face(0), face(1), face(2), ambiguous, reviewed_competition],
        &fixture.version,
    )
    .unwrap();
    fixture.show_new_source();
    let (tx, groups) = stage_people_groups(
        &mut fixture.db,
        "old",
        std::slice::from_ref(&fixture.root),
        None,
        &[],
        &Default::default(),
    )
    .unwrap();
    assert_eq!(groups.len(), 5);
    let newest = groups
        .iter()
        .find(|group| group.members[0].face.face_index == 3)
        .unwrap();
    assert!(newest.name.is_empty());
    let id = newest.id.clone();
    tx.commit().unwrap();
    assert_eq!(
        person_for_face(&fixture.db, &ambiguous_key).unwrap(),
        Some((id, String::new()))
    );
    assert_eq!(
        person_for_face(&fixture.db, &fixture.reviewed_key).unwrap(),
        Some(("reviewed-id".into(), "Reviewed 世界".into()))
    );
}

#[test]
fn obsolete_people_publication_preserves_embeddings_state_ledger_and_reviewed_identity() {
    let mut fixture = Fixture::new();
    let (fence, invalidate) = crate::ai_index::test_generation_fence();
    let prepared = fixture.stage().unwrap();
    invalidate();
    assert!(!prepared.commit_if_current(&fence).unwrap());
    fixture.assert_preserved();
    assert_eq!(std::fs::read(&fixture.path).unwrap(), b"new face source");
}

#[test]
fn busy_people_publication_rolls_back_for_retry() {
    let mut fixture = Fixture::new();
    let (fence, _invalidate) = crate::ai_index::test_generation_fence();
    let prepared = fixture.stage().unwrap();
    assert!(!fence
        .with_test_control_lock(|| prepared.commit_if_current(&fence))
        .unwrap());
    fixture.assert_preserved();
}

#[test]
fn current_people_publication_commits_all_faces_and_ledger_without_regrouping() {
    let mut fixture = Fixture::new();
    let (fence, _invalidate) = crate::ai_index::test_generation_fence();
    assert!(fixture.stage().unwrap().commit_if_current(&fence).unwrap());
    let state: (i64, String, String, i64) = fixture
        .db
        .query_row(
            "SELECT modified_unix,detector_key,embedder_key,faces FROM face_index_state",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(state, (20, "new-detector".into(), "new".into(), 2));
    let mut statement = fixture.db.prepare("SELECT face_index,dimensions,vector,landmarks FROM face_embeddings ORDER BY face_index").unwrap();
    let rows: Vec<(i64, i64, Vec<u8>, Vec<u8>)> = statement
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(rows.len(), 2);
    for (index, (face_index, dimensions, vector, landmarks)) in rows.iter().enumerate() {
        assert_eq!((*face_index, *dimensions), (index as i64, 128));
        assert_eq!(*vector, encode_f32(&fixture.records[index].embedding));
        assert_eq!(
            *landmarks,
            encode_f32(&fixture.records[index].detection.landmarks)
        );
    }
    assert!(crate::source_version::matches(
        &fixture.db,
        &fixture.root,
        &fixture.path,
        &fixture.version
    )
    .unwrap());
    fixture.assert_reviewed_identity_preserved();
    assert_eq!(std::fs::read(&fixture.path).unwrap(), b"new face source");
}

#[test]
fn failed_people_commit_rolls_back_and_releases_generation_control() {
    let mut fixture = Fixture::new();
    fixture
        .db
        .execute("DELETE FROM models WHERE key='new'", [])
        .unwrap();
    let (fence, invalidate) = crate::ai_index::test_generation_fence();
    assert!(fixture.stage().unwrap().commit_if_current(&fence).is_err());
    fixture.assert_preserved();
    invalidate();
    assert!(fence.cancelled());
}

#[test]
fn same_size_and_timestamp_replacement_refuses_people_publication() {
    let mut fixture = Fixture::new();
    let time = std::fs::metadata(&fixture.path)
        .unwrap()
        .modified()
        .unwrap();
    std::fs::write(&fixture.path, b"bad face source").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&fixture.path)
        .unwrap()
        .set_times(std::fs::FileTimes::new().set_modified(time))
        .unwrap();
    assert!(fixture.stage().is_err());
    fixture.assert_preserved();
    assert_eq!(std::fs::read(&fixture.path).unwrap(), b"bad face source");
}

#[test]
fn valid_no_face_result_clears_cache_but_preserves_reviewed_identity() {
    let mut fixture = Fixture::new();
    fixture.records.clear();
    let (fence, _invalidate) = crate::ai_index::test_generation_fence();
    assert!(fixture.stage().unwrap().commit_if_current(&fence).unwrap());
    let faces: i64 = fixture
        .db
        .query_row("SELECT COUNT(*) FROM face_embeddings", [], |r| r.get(0))
        .unwrap();
    let state: i64 = fixture
        .db
        .query_row("SELECT faces FROM face_index_state", [], |r| r.get(0))
        .unwrap();
    assert_eq!((faces, state), (0, 0));
    assert!(crate::source_version::matches(
        &fixture.db,
        &fixture.root,
        &fixture.path,
        &fixture.version
    )
    .unwrap());
    fixture.assert_reviewed_identity_preserved();
}

#[test]
fn group_rescan_does_not_replace_an_existing_face_or_publish_against_changed_rows() {
    let mut fixture = Fixture::new();
    let mut added = face(1);
    added.detection.x = 120.;
    store_faces(
        &mut fixture.db,
        &fixture.root,
        &fixture.path,
        20,
        "new-detector",
        "old",
        &[face(0)],
        &fixture.version,
    )
    .unwrap();
    let existing = saved_detections(&fixture.db, &fixture.root, &fixture.path, 1).unwrap();
    let update = FacePublication {
        root: &fixture.root,
        path: &fixture.path,
        modified: 20,
        detector_key: "new-detector",
        embedder_key: "old",
        faces: std::slice::from_ref(&added),
        version: &fixture.version,
    };
    let before = embedding_snapshot(&fixture.db);
    drop(
        update
            .stage_rescan(&mut fixture.db, &existing)
            .unwrap()
            .unwrap(),
    );
    assert_eq!(before, embedding_snapshot(&fixture.db));
    fixture
        .db
        .execute("UPDATE face_embeddings SET x=x+5", [])
        .unwrap();
    assert!(update
        .stage_rescan(&mut fixture.db, &existing)
        .unwrap()
        .is_none());
    fixture
        .db
        .execute("UPDATE face_embeddings SET x=x-5", [])
        .unwrap();
    update
        .stage_rescan(&mut fixture.db, &existing)
        .unwrap()
        .unwrap()
        .commit()
        .unwrap();
    assert!(update
        .stage_rescan(&mut fixture.db, &existing)
        .unwrap()
        .is_none());
    let after = saved_detections(&fixture.db, &fixture.root, &fixture.path, 2).unwrap();
    assert!(after.starts_with(&existing));
    assert!(after[1] == added.detection);
    fixture.assert_reviewed_identity_preserved();
}
