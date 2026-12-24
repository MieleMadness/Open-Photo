//! Observe saved face/person records only. Never group people or load models/media.
use super::*;
const MAX_PEOPLE_ROW: usize = 16 * 1024;
struct SavedFaceLink {
    root: String,
    path: String,
    index: i64,
    key: String,
}
// Identifiers come only from fixed table/column lists at the call sites below.
fn bounded_sql(table: &str, columns: &[&str], order: &str) -> String {
    let size = columns
        .iter()
        .map(|c| format!("length(CAST({c} AS BLOB))"))
        .collect::<Vec<_>>()
        .join("+");
    let fields = columns
        .iter()
        .map(|c| format!("CASE WHEN {size}<=?1 THEN {c} END"))
        .collect::<Vec<_>>()
        .join(",");
    format!("SELECT {size},{fields} FROM {table} ORDER BY {order}")
}
fn person_label(id: &str) -> Result<(), String> {
    label(id, 120)
}
fn digest_key(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}
impl Scan<'_> {
    fn people_row(&mut self, row: &rusqlite::Row<'_>) -> Result<(), String> {
        let size: usize = row.get(0).map_err(|_| "Invalid People cache row size")?;
        self.library_row(
            size,
            MAX_PEOPLE_ROW,
            "People cache exceeds the review byte budget",
        )
    }
    pub(super) fn people_cache_references(&mut self, db: &Connection) -> Result<(), String> {
        self.record(b"available")?;
        self.note("Saved face index/embedding records and person assignments are library-wide lexical candidates, not current recognition, biometric identity, live-worker state or media ownership");
        self.note("Person names/IDs, face keys, geometry, landmarks, vectors, model policies and source versions are fingerprinted locally and are not included in candidate responses");
        self.note("Saved index counts, embeddings and person links are observed independently; no current result consistency or complete ownership mapping is established");
        let people = if self.table_present(db, "people")? {
            self.saved_people(db)?
        } else {
            HashSet::new()
        };
        let assignments = if self.table_present(db, "person_faces")? {
            self.saved_person_faces(db)?
        } else {
            BTreeMap::new()
        };
        let assigned_people = assignments.values().collect::<HashSet<_>>();
        if people.iter().any(|id| !assigned_people.contains(id)) {
            self.note("Some saved people have no assignment records; their media relationships remain unmapped");
        }
        if self.table_present(db, "face_index_state")? {
            self.saved_face_state(db)?;
        }
        let (keys, selected) = if self.table_present(db, "face_embeddings")? {
            self.saved_face_embeddings(db, &assignments)?
        } else {
            (HashSet::new(), vec![])
        };
        if assignments.keys().any(|key| !keys.contains(key)) {
            self.note("Some saved person assignments have no matching cached face key; their media relationships remain unmapped");
        }
        if assignments.values().any(|owner| !people.contains(owner)) {
            self.note("Some saved person assignments lack a person record; names and person availability are unchecked");
        }
        for face in selected {
            (self.check)()?;
            if let Some(owner) = assignments.get(&face.key) {
                let suffix = if people.contains(owner) {
                    ""
                } else {
                    " — person record unavailable"
                };
                self.search_cache_candidate(
                    &face.root,
                    &face.path,
                    "faces.person_faces",
                    Some(&face.index.to_string()),
                    &format!(
                        "Saved person assignment for face {}{suffix}",
                        face.index + 1
                    ),
                )?;
            }
        }
        for (table, namespace, name) in [
            (
                "ai_source_versions",
                "faces.ai_source_versions",
                "Saved face-cache source binding",
            ),
            (
                "ai_staged_versions",
                "faces.ai_staged_versions",
                "Saved face-cache staged source binding",
            ),
        ] {
            if self.table_present(db, table)? {
                self.cache_source_versions(db, table, namespace, name)?;
            }
        }
        Ok(())
    }
    fn saved_people(&mut self, db: &Connection) -> Result<HashSet<String>, String> {
        let mut statement = db
            .prepare(&bounded_sql("people", &["id", "name"], "id"))
            .map_err(|_| "Saved people schema is unsupported")?;
        let mut rows = statement
            .query([MAX_PEOPLE_ROW])
            .map_err(|_| "Saved people snapshot is unavailable")?;
        let mut people = HashSet::new();
        while let Some(row) = rows.next().map_err(|_| "Saved person row is unavailable")? {
            self.people_row(row)?;
            let id: String = row.get(1).map_err(|_| "Invalid saved person ID")?;
            let name: String = row.get(2).map_err(|_| "Invalid saved person name")?;
            person_label(&id)?;
            // Legacy import permits control characters; names remain bounded opaque private text.
            if name.len() > 200 || !people.insert(id.clone()) {
                return Err("Saved person metadata is invalid or duplicated".into());
            }
            self.stream(&serde_json::to_vec(&(&id, &name)).map_err(|e| e.to_string())?)?;
        }
        Ok(people)
    }
    fn saved_person_faces(&mut self, db: &Connection) -> Result<BTreeMap<String, String>, String> {
        let mut statement = db
            .prepare(&bounded_sql(
                "person_faces",
                &["face_key", "person_id"],
                "face_key",
            ))
            .map_err(|_| "Saved person assignment schema is unsupported")?;
        let mut rows = statement
            .query([MAX_PEOPLE_ROW])
            .map_err(|_| "Saved person assignment snapshot is unavailable")?;
        let mut assignments = BTreeMap::new();
        while let Some(row) = rows
            .next()
            .map_err(|_| "Saved person assignment row is unavailable")?
        {
            self.people_row(row)?;
            let key: String = row
                .get(1)
                .map_err(|_| "Invalid saved face assignment key")?;
            let person: String = row
                .get(2)
                .map_err(|_| "Invalid saved assignment person ID")?;
            person_label(&person)?;
            if !digest_key(&key) || assignments.insert(key.clone(), person.clone()).is_some() {
                return Err("Saved person assignment is invalid or duplicated".into());
            }
            self.stream(&serde_json::to_vec(&(&key, &person)).map_err(|e| e.to_string())?)?;
        }
        Ok(assignments)
    }
    fn saved_face_state(&mut self, db: &Connection) -> Result<(), String> {
        let columns = [
            "root",
            "path",
            "modified_unix",
            "detector_key",
            "embedder_key",
            "faces",
        ];
        let mut statement = db
            .prepare(&bounded_sql("face_index_state", &columns, "root,path"))
            .map_err(|_| "Saved face index schema is unsupported")?;
        let mut rows = statement
            .query([MAX_PEOPLE_ROW])
            .map_err(|_| "Saved face index snapshot is unavailable")?;
        let mut previous = None;
        while let Some(row) = rows
            .next()
            .map_err(|_| "Saved face index row is unavailable")?
        {
            self.people_row(row)?;
            let root: String = row.get(1).map_err(|_| "Invalid face index root")?;
            let path: String = row.get(2).map_err(|_| "Invalid face index path")?;
            let modified: i64 = row.get(3).map_err(|_| "Invalid face index timestamp")?;
            let detector: String = row.get(4).map_err(|_| "Invalid face detector policy")?;
            let embedder: String = row.get(5).map_err(|_| "Invalid face embedder policy")?;
            let faces: i64 = row.get(6).map_err(|_| "Invalid saved face count")?;
            label(&detector, 1024)?;
            label(&embedder, 1024)?;
            if modified < 0
                || !(0..=100).contains(&faces)
                || repeated(&mut previous, (root.clone(), path.clone()))
            {
                return Err("Saved face index metadata is invalid or duplicated".into());
            }
            self.stream(
                &serde_json::to_vec(&(&root, &path, modified, &detector, &embedder, faces))
                    .map_err(|e| e.to_string())?,
            )?;
            self.search_cache_candidate(
                &root,
                &path,
                "faces.face_index_state",
                None,
                "Saved face index record",
            )?;
        }
        Ok(())
    }
    /// Returns the assigned face keys that were found, and the faces of the selected files.
    fn saved_face_embeddings(
        &mut self,
        db: &Connection,
        assignments: &BTreeMap<String, String>,
    ) -> Result<(HashSet<String>, Vec<SavedFaceLink>), String> {
        let columns = [
            "root",
            "path",
            "face_index",
            "modified_unix",
            "detector_key",
            "embedder_key",
            "x",
            "y",
            "width",
            "height",
            "score",
            "landmarks",
            "dimensions",
            "vector",
        ];
        let mut statement = db
            .prepare(&bounded_sql(
                "face_embeddings",
                &columns,
                "root,path,face_index",
            ))
            .map_err(|_| "Saved face embedding schema is unsupported")?;
        let mut rows = statement
            .query([MAX_PEOPLE_ROW])
            .map_err(|_| "Saved face embedding snapshot is unavailable")?;
        let mut previous = None;
        let mut keys = HashSet::new();
        let mut selected = vec![];
        while let Some(row) = rows
            .next()
            .map_err(|_| "Saved face embedding row is unavailable")?
        {
            self.people_row(row)?;
            let root: String = row.get(1).map_err(|_| "Invalid face embedding root")?;
            let path: String = row.get(2).map_err(|_| "Invalid face embedding path")?;
            let index: i64 = row.get(3).map_err(|_| "Invalid saved face index")?;
            let modified: i64 = row.get(4).map_err(|_| "Invalid face embedding timestamp")?;
            let detector: String = row.get(5).map_err(|_| "Invalid face detector policy")?;
            let embedder: String = row.get(6).map_err(|_| "Invalid face embedder policy")?;
            let geometry = (7..=11)
                .map(|i| row.get::<_, f64>(i))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| "Invalid saved face geometry")?;
            let landmarks: Vec<u8> = row.get(12).map_err(|_| "Invalid saved face landmarks")?;
            let dimensions: i64 = row
                .get(13)
                .map_err(|_| "Invalid face embedding dimensions")?;
            let vector: Vec<u8> = row.get(14).map_err(|_| "Invalid face embedding bytes")?;
            label(&detector, 1024)?;
            label(&embedder, 1024)?;
            if !(0..100).contains(&index)
                || modified < 0
                || dimensions != 128
                || vector.len() != 512
                || landmarks.len() != 40
                || !geometry.iter().all(|v| v.is_finite())
                || geometry[0] < 0.0
                || geometry[1] < 0.0
                || geometry[2] <= 0.0
                || geometry[3] <= 0.0
                || !(0.0..=1.0).contains(&geometry[4])
                || !landmarks
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|b| f32::from_le_bytes(*b).is_finite())
                || repeated(&mut previous, (root.clone(), path.clone(), index))
            {
                return Err(
                    "Saved face embedding metadata is invalid, duplicated or unsupported".into(),
                );
            }
            self.stream(
                &serde_json::to_vec(&(
                    &root, &path, index, modified, &detector, &embedder, &geometry, dimensions,
                ))
                .map_err(|e| e.to_string())?,
            )?;
            self.stream(&landmarks)?;
            self.stream(&vector)?;
            let key = crate::ai_faces::face_key(&embedder, &vector);
            if assignments.contains_key(&key) {
                keys.insert(key.clone());
            }
            let before = self.references;
            self.search_cache_candidate(
                &root,
                &path,
                "faces.face_embeddings",
                Some(&index.to_string()),
                &format!("Saved face embedding {}", index + 1),
            )?;
            if self.references > before {
                selected.push(SavedFaceLink {
                    root,
                    path,
                    index,
                    key,
                });
            }
        }
        Ok((keys, selected))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{selection, settings as saved_settings, ROOT};
    use super::*;
    use rusqlite::params;
    fn cache() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE people(id TEXT,name TEXT);CREATE TABLE person_faces(face_key TEXT,person_id TEXT);CREATE TABLE face_index_state(root TEXT,path TEXT,modified_unix INTEGER,detector_key TEXT,embedder_key TEXT,faces INTEGER);CREATE TABLE face_embeddings(root TEXT,path TEXT,face_index INTEGER,modified_unix INTEGER,detector_key TEXT,embedder_key TEXT,x REAL,y REAL,width REAL,height REAL,score REAL,landmarks BLOB,dimensions INTEGER,vector BLOB);CREATE TABLE ai_source_versions(root TEXT,path TEXT,version TEXT);CREATE TABLE ai_staged_versions(root TEXT,path TEXT,version TEXT)").unwrap();
        db
    }
    fn state(db: &Connection, path: &str) {
        db.execute(
            "INSERT INTO face_index_state VALUES(?1,?2,10,'private-detector','private-embedder',1)",
            params![ROOT, path],
        )
        .unwrap();
    }
    fn face(db: &Connection, path: &str, index: i64) {
        db.execute("INSERT INTO face_embeddings VALUES(?1,?2,?3,10,'private-detector','private-embedder',1000,2000,320,48,0.9,zeroblob(40),128,zeroblob(512))",params![ROOT,path,index]).unwrap();
    }
    fn key() -> String {
        crate::ai_faces::face_key("private-embedder", &[0; 512])
    }
    fn person(db: &Connection) {
        db.execute(
            "INSERT INTO people VALUES('private-person','Private Person Name')",
            [],
        )
        .unwrap();
        db.execute(
            "INSERT INTO person_faces VALUES(?1,'private-person')",
            [key()],
        )
        .unwrap();
    }
    fn review(settings: &Connection, db: Option<&Connection>) -> Result<(Impact, String), String> {
        scan_with_stores(
            settings,
            Stores {
                people_cache: db,
                ..Default::default()
            },
            &selection(),
            &[None],
            &|| Ok(()),
        )
    }
    #[test]
    fn saved_faces_and_person_links_are_private_distinct_library_wide_candidates() {
        let settings = saved_settings();
        let db = cache();
        state(&db, &selection()[0].path);
        face(&db, &selection()[0].path, 0);
        face(&db, &selection()[0].path, 1);
        person(&db);
        for table in ["ai_source_versions", "ai_staged_versions"] {
            db.execute(
                &format!("INSERT INTO {table} VALUES(?1,?2,'private-version')"),
                params![ROOT, selection()[0].path],
            )
            .unwrap();
        }
        let changes = (settings.total_changes(), db.total_changes());
        let (impact, _) = review(&settings, Some(&db)).unwrap();
        assert!(!impact.complete);
        let refs = impact.items[0]
            .references
            .iter()
            .filter(|r| r.kind == "ai_cache")
            .collect::<Vec<_>>();
        assert_eq!(refs.len(), 7);
        assert_eq!(refs.iter().map(|r| &r.id).collect::<HashSet<_>>().len(), 7);
        assert!(refs.iter().all(|r| r.workspace_id.is_none()
            && r.workspace_name.is_none()
            && r.revision.is_none()
            && r.history_id.is_none()
            && r.source_snapshot.is_none()));
        let json = serde_json::to_string(&impact).unwrap();
        for private in [
            "private-detector",
            "private-embedder",
            "private-person",
            "Private Person Name",
            "private-version",
            &key(),
        ] {
            assert!(!json.contains(private));
        }
        assert_eq!(changes, (settings.total_changes(), db.total_changes()));
    }
    #[test]
    fn assignments_require_exact_saved_model_vector_keys_and_cover_each_matching_path() {
        let settings = saved_settings();
        let db = cache();
        face(&db, &selection()[0].path, 0);
        person(&db);
        let before = review(&settings, Some(&db)).unwrap();
        assert!(before.0.items[0]
            .references
            .iter()
            .any(|r| r.name.starts_with("Saved person assignment")));
        for update in [
            "embedder_key='different-model'",
            "vector=CAST(x'01'||substr(vector,2) AS BLOB)",
        ] {
            let settings = saved_settings();
            let db = cache();
            face(&db, &selection()[0].path, 0);
            person(&db);
            db.execute(&format!("UPDATE face_embeddings SET {update}"), [])
                .unwrap();
            let (impact, stamp) = review(&settings, Some(&db)).unwrap();
            assert_ne!(before.1, stamp);
            assert!(!impact.items[0]
                .references
                .iter()
                .any(|r| r.name.starts_with("Saved person assignment")));
            assert!(impact
                .limitations
                .iter()
                .any(|s| s.contains("no matching cached face key")));
        }
        let mut selected = selection();
        let mut other = selected[0].clone();
        other.path = format!("{ROOT}/other.jpg");
        selected.push(other);
        face(&db, &selected[1].path, 0);
        let (impact, _) = scan_with_stores(
            &settings,
            Stores {
                people_cache: Some(&db),
                ..Default::default()
            },
            &selected,
            &[None, None],
            &|| Ok(()),
        )
        .unwrap();
        assert!(impact.items.iter().all(|i| i
            .references
            .iter()
            .any(|r| r.name == "Saved person assignment for face 1")));
    }
    #[test]
    fn dangling_and_unmapped_people_are_disclosed_without_inventing_media_owners() {
        let settings = saved_settings();
        let db = cache();
        face(&db, &selection()[0].path, 0);
        person(&db);
        db.execute("DELETE FROM people", []).unwrap();
        let (impact, _) = review(&settings, Some(&db)).unwrap();
        assert!(impact.items[0]
            .references
            .iter()
            .any(|r| r.name.ends_with("person record unavailable")));
        assert!(impact
            .limitations
            .iter()
            .any(|s| s.contains("lack a person record")));
        db.execute("UPDATE person_faces SET face_key=?1", ["a".repeat(64)])
            .unwrap();
        db.execute("INSERT INTO people VALUES('unlinked','')", [])
            .unwrap();
        let (impact, _) = review(&settings, Some(&db)).unwrap();
        assert!(!impact.items[0]
            .references
            .iter()
            .any(|r| r.name.starts_with("Saved person assignment")));
        assert!(impact
            .limitations
            .iter()
            .any(|s| s.contains("people have no assignment")));
        assert!(impact
            .limitations
            .iter()
            .any(|s| s.contains("no matching cached face key")));
    }
    #[test]
    fn all_saved_people_assignment_index_and_embedding_fields_affect_unrelated_freshness() {
        for (table, updates) in [
            (
                "people",
                &["id='other-person'", "name='Changed private name'"][..],
            ),
            (
                "person_faces",
                &[
                    "face_key=lower(hex(zeroblob(32)))",
                    "person_id='other-person'",
                ][..],
            ),
            (
                "face_index_state",
                &[
                    "root='C:/Other',path='C:/Other/other.jpg'",
                    "path='C:/Media/other.jpg'",
                    "modified_unix=11",
                    "detector_key='different'",
                    "embedder_key='different'",
                    "faces=0",
                ][..],
            ),
            (
                "face_embeddings",
                &[
                    "root='C:/Other',path='C:/Other/other.jpg'",
                    "path='C:/Media/other.jpg'",
                    "face_index=1",
                    "modified_unix=11",
                    "detector_key='different'",
                    "embedder_key='different'",
                    "x=7",
                    "y=7",
                    "width=7",
                    "height=7",
                    "score=0.8",
                    "landmarks=CAST(x'01'||substr(landmarks,2) AS BLOB)",
                    "vector=CAST(x'01'||substr(vector,2) AS BLOB)",
                ][..],
            ),
        ] {
            for update in updates {
                let settings = saved_settings();
                let db = cache();
                state(&db, "C:/Media/unrelated.jpg");
                face(&db, "C:/Media/unrelated.jpg", 0);
                person(&db);
                let (before, stamp) = review(&settings, Some(&db)).unwrap();
                db.execute(&format!("UPDATE {table} SET {update}"), [])
                    .unwrap();
                let (after, next) = review(&settings, Some(&db)).unwrap();
                assert_ne!(stamp, next, "{table}: {update}");
                assert_eq!(
                    before.items[0].references.len(),
                    after.items[0].references.len()
                );
            }
        }
    }
    #[test]
    fn missing_empty_removed_and_partial_people_formats_are_distinct_without_migration() {
        let settings = saved_settings();
        let db = cache();
        let unavailable = review(&settings, None).unwrap();
        let empty = review(&settings, Some(&db)).unwrap().1;
        assert_ne!(unavailable.1, empty);
        assert!(unavailable
            .0
            .limitations
            .iter()
            .any(|s| s.contains("People cache store is unavailable")));
        for table in [
            "people",
            "person_faces",
            "face_index_state",
            "face_embeddings",
            "ai_source_versions",
            "ai_staged_versions",
        ] {
            let db = cache();
            let stamp = review(&settings, Some(&db)).unwrap().1;
            db.execute_batch(&format!("DROP TABLE {table}")).unwrap();
            let (impact, missing) = review(&settings, Some(&db)).unwrap();
            assert_ne!(stamp, missing);
            assert!(impact
                .limitations
                .iter()
                .any(|s| s.contains(&format!("{table} is unavailable"))));
            db.execute_batch(&format!("CREATE TABLE {table}(unrecognized TEXT)"))
                .unwrap();
            assert!(review(&settings, Some(&db)).is_err());
        }
    }
    #[test]
    fn invalid_people_and_assignment_types_sizes_and_duplicates_refuse_review() {
        for (table, updates) in [
            (
                "people",
                &[
                    "id=''",
                    "id=printf('%0121d',1)",
                    "name=NULL",
                    "name=zeroblob(10)",
                    "name=printf('%0201d',1)",
                    "name=printf('%020000d',1)",
                ][..],
            ),
            (
                "person_faces",
                &[
                    "face_key='legacy'",
                    "face_key=NULL",
                    "person_id=''",
                    "person_id=printf('%0121d',1)",
                ][..],
            ),
        ] {
            for update in updates {
                let settings = saved_settings();
                let db = cache();
                person(&db);
                db.execute(&format!("UPDATE {table} SET {update}"), [])
                    .unwrap();
                assert!(review(&settings, Some(&db)).is_err(), "{table}: {update}");
            }
        }
        for table in [
            "people",
            "person_faces",
            "face_index_state",
            "face_embeddings",
        ] {
            let settings = saved_settings();
            let db = cache();
            person(&db);
            state(&db, &selection()[0].path);
            face(&db, &selection()[0].path, 0);
            db.execute(&format!("INSERT INTO {table} SELECT * FROM {table}"), [])
                .unwrap();
            assert!(review(&settings, Some(&db)).is_err(), "{table}");
        }
    }
    #[test]
    fn invalid_face_index_paths_counts_and_policies_refuse_review() {
        for update in [
            "root='relative'",
            "path='C:/Media-old/one.jpg'",
            "path='C:/Media/../one.jpg'",
            "modified_unix=-1",
            "modified_unix=NULL",
            "faces=-1",
            "faces=101",
            "faces=0.5",
            "detector_key=''",
            "embedder_key=printf('%01025d',1)",
        ] {
            let settings = saved_settings();
            let db = cache();
            state(&db, &selection()[0].path);
            db.execute(&format!("UPDATE face_index_state SET {update}"), [])
                .unwrap();
            assert!(review(&settings, Some(&db)).is_err(), "{update}");
        }
    }
    #[test]
    fn invalid_embedding_layout_geometry_and_landmark_values_refuse_review() {
        for update in [
            "face_index=-1",
            "face_index=100",
            "face_index=0.5",
            "modified_unix=-1",
            "dimensions=127",
            "vector=NULL",
            "vector='not a blob'",
            "vector=zeroblob(513)",
            "vector=zeroblob(20000)",
            "landmarks=zeroblob(39)",
            "landmarks=CAST(x'0000c07f'||substr(landmarks,5) AS BLOB)",
            "x=-1",
            "y=-1",
            "width=0",
            "height=-1",
            "score=1.01",
            "score=1e999",
            "x=NULL",
            "path='C:/Elsewhere/one.jpg'",
            "embedder_key=''",
        ] {
            let settings = saved_settings();
            let db = cache();
            face(&db, &selection()[0].path, 0);
            db.execute(&format!("UPDATE face_embeddings SET {update}"), [])
                .unwrap();
            assert!(review(&settings, Some(&db)).is_err(), "{update}");
        }
    }
    #[test]
    fn zero_face_states_pixel_boxes_negative_landmarks_and_legacy_private_names_are_valid() {
        let settings = saved_settings();
        let db = cache();
        state(&db, &selection()[0].path);
        db.execute("UPDATE face_index_state SET faces=0", [])
            .unwrap();
        let (impact, _) = review(&settings, Some(&db)).unwrap();
        assert!(impact.items[0]
            .references
            .iter()
            .any(|r| r.name == "Saved face index record"));
        face(&db, &selection()[0].path, 99);
        person(&db);
        db.execute("UPDATE people SET name=?1", ["legacy\nname\u{0}"])
            .unwrap();
        let negative = (-1.0f32).to_le_bytes().repeat(10);
        db.execute("UPDATE face_embeddings SET landmarks=?1", [negative])
            .unwrap();
        let (impact, _) = review(&settings, Some(&db)).unwrap();
        assert!(impact.items[0]
            .references
            .iter()
            .any(|r| r.name == "Saved person assignment for face 100"));
    }
    #[test]
    fn face_binding_namespaces_do_not_collide_with_image_or_ocr_bindings() {
        let settings = saved_settings();
        let db = cache();
        let image = cache();
        let ocr = cache();
        for store in [&db, &image, &ocr] {
            for table in ["ai_source_versions", "ai_staged_versions"] {
                store
                    .execute(
                        &format!("INSERT INTO {table} VALUES(?1,?2,'version')"),
                        params![ROOT, selection()[0].path],
                    )
                    .unwrap();
            }
        }
        let (impact, _) = scan_with_stores(
            &settings,
            Stores {
                people_cache: Some(&db),
                image_cache: Some(&image),
                ocr_cache: Some(&ocr),
                ..Default::default()
            },
            &selection(),
            &[None],
            &|| Ok(()),
        )
        .unwrap();
        let refs = impact.items[0]
            .references
            .iter()
            .filter(|r| r.kind == "ai_cache")
            .collect::<Vec<_>>();
        assert_eq!(refs.len(), 6);
        assert_eq!(refs.iter().map(|r| &r.id).collect::<HashSet<_>>().len(), 6);
        let stamp = review(&settings, Some(&db)).unwrap().1;
        db.execute("UPDATE ai_source_versions SET version='changed'", [])
            .unwrap();
        assert_ne!(stamp, review(&settings, Some(&db)).unwrap().1);
    }
    #[test]
    fn people_table_additions_and_removals_invalidate_even_without_path_candidates() {
        for table in [
            "people",
            "person_faces",
            "face_index_state",
            "face_embeddings",
        ] {
            let settings = saved_settings();
            let db = cache();
            person(&db);
            state(&db, "C:/Media/unrelated.jpg");
            face(&db, "C:/Media/unrelated.jpg", 0);
            let before = review(&settings, Some(&db)).unwrap().1;
            db.execute(&format!("DELETE FROM {table}"), []).unwrap();
            assert_ne!(before, review(&settings, Some(&db)).unwrap().1);
        }
    }
    #[test]
    fn people_rows_for_other_files_stream_but_candidates_share_one_limit() {
        let settings = saved_settings();
        let db = cache();
        for i in 0..1000 {
            db.execute("INSERT INTO people VALUES(?1,'')", [format!("person-{i}")])
                .unwrap();
        }
        state(&db, &selection()[0].path);
        assert!(review(&settings, Some(&db)).is_ok());
        let db = cache();
        let root = format!("C:/{}", "r".repeat(3990));
        for i in 0..1000 {
            db.execute(
                "INSERT INTO face_index_state VALUES(?1,?2,1,?3,?3,0)",
                params![root, format!("{root}/{i}.jpg"), "m".repeat(1024)],
            )
            .unwrap();
        }
        assert!(review(&settings, Some(&db)).is_ok());
        let db = cache();
        person(&db);
        for i in 0..100 {
            face(&db, &selection()[0].path, i);
        }
        let mut selected = selection();
        let mut other = selected[0].clone();
        other.path = format!("{ROOT}/other.jpg");
        selected.push(other);
        for i in 0..100 {
            face(&db, &selected[1].path, i);
        }
        assert!(scan_with_stores(
            &settings,
            Stores {
                people_cache: Some(&db),
                ..Default::default()
            },
            &selected,
            &[None, None],
            &|| Ok(())
        )
        .unwrap_err()
        .contains("256 candidates"));
    }
    #[test]
    fn cancellation_brackets_people_rows_payloads_and_linked_candidates() {
        use std::cell::Cell;
        let settings = saved_settings();
        let db = cache();
        person(&db);
        state(&db, &selection()[0].path);
        face(&db, &selection()[0].path, 0);
        let count = Cell::new(0);
        let run = |check: &dyn Fn() -> Result<(), String>| {
            scan_with_stores(
                &settings,
                Stores {
                    people_cache: Some(&db),
                    ..Default::default()
                },
                &selection(),
                &[None],
                check,
            )
        };
        run(&|| {
            count.set(count.get() + 1);
            Ok(())
        })
        .unwrap();
        for stop in 1..=count.get() {
            let at = Cell::new(0);
            assert_eq!(
                run(&|| {
                    at.set(at.get() + 1);
                    if at.get() == stop {
                        Err("People fixture cancelled".into())
                    } else {
                        Ok(())
                    }
                })
                .unwrap_err(),
                "People fixture cancelled"
            );
        }
    }
}
