//! Read existing cache rows only: no model loading, media opens or cache migration.
use super::*;
const MAX_CACHE_ROW: usize = 16 * 1024;
impl Scan<'_> {
    pub(super) fn image_cache_references(&mut self, db: &Connection) -> Result<(), String> {
        self.record(b"available")?;
        self.note("Saved image search cache and source-version bindings are library-wide lexical candidates, not current results, workspace ownership or physical identity");
        self.note("Bounded image embedding bytes are fingerprinted locally; vectors, model keys and source versions are not included in candidate responses");
        if self.table_present(db, "semantic_embeddings")? {
            self.image_embeddings(db)?;
        }
        for table in ["ai_source_versions", "ai_staged_versions"] {
            if self.table_present(db, table)? {
                self.cache_source_versions(
                    db,
                    table,
                    table,
                    if table == "ai_source_versions" {
                        "Saved search-cache source binding"
                    } else {
                        "Saved search-cache staged source binding"
                    },
                )?;
            }
        }
        self.video_cache_references(db)?;
        Ok(())
    }
    pub(super) fn search_cache_candidate(
        &mut self,
        root: &str,
        path: &str,
        table: &str,
        record_key: Option<&str>,
        name: &str,
    ) -> Result<(), String> {
        let root_key = key(root)?;
        let path_key = key(path)?;
        if !within(&path_key, &root_key) {
            return Err("Search cache path is outside its saved folder".into());
        }
        let encoded = match record_key {
            Some(record_key) => serde_json::to_vec(&(table, root, path, record_key)),
            None => serde_json::to_vec(&(table, root, path)),
        }
        .map_err(|e| e.to_string())?;
        let id = format!("{:x}", Sha256::digest(encoded));
        for index in 0..self.keys.len() {
            (self.check)()?;
            if self.keys[index].is(&path_key) {
                self.add(
                    index,
                    Reference {
                        kind: "ai_cache",
                        workspace_id: None,
                        workspace_name: None,
                        name: name.into(),
                        id: id.clone(),
                        revision: None,
                        history_id: None,
                        source_snapshot: None,
                    },
                )?;
            }
        }
        Ok(())
    }
    fn image_embeddings(&mut self, db: &Connection) -> Result<(), String> {
        let columns = [
            "root",
            "path",
            "modified_unix",
            "model_sha256",
            "dimensions",
            "vector",
        ];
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
        let mut statement = db
            .prepare(&format!(
                "SELECT {size},{fields} FROM semantic_embeddings ORDER BY root,path"
            ))
            .map_err(|_| "Image embedding schema is unsupported")?;
        let mut rows = statement
            .query([MAX_CACHE_ROW])
            .map_err(|_| "Image embedding snapshot is unavailable")?;
        let mut previous = None;
        while let Some(row) = rows
            .next()
            .map_err(|_| "Image embedding row is unavailable")?
        {
            let size: usize = row.get(0).map_err(|_| "Invalid image embedding size")?;
            self.library_row(
                size,
                MAX_CACHE_ROW,
                "Image embeddings exceed the review byte budget",
            )?;
            let root: String = row.get(1).map_err(|_| "Invalid image embedding root")?;
            let path: String = row.get(2).map_err(|_| "Invalid image embedding path")?;
            let modified: i64 = row
                .get(3)
                .map_err(|_| "Invalid image embedding timestamp")?;
            let model: String = row.get(4).map_err(|_| "Invalid image embedding model")?;
            let dimensions: i64 = row
                .get(5)
                .map_err(|_| "Invalid image embedding dimensions")?;
            let vector: Vec<u8> = row.get(6).map_err(|_| "Invalid image embedding bytes")?;
            label(&model, 1024)?;
            if modified < 0
                || dimensions != 512
                || vector.len() != 2048
                || repeated(&mut previous, (root.clone(), path.clone()))
            {
                return Err(
                    "Image embedding metadata is invalid, duplicated or unsupported".into(),
                );
            }
            self.stream(
                &serde_json::to_vec(&(&root, &path, modified, &model, dimensions))
                    .map_err(|e| e.to_string())?,
            )?;
            self.stream(&vector)?;
            self.search_cache_candidate(
                &root,
                &path,
                "semantic_embeddings",
                None,
                "Saved image search embedding",
            )?;
        }
        Ok(())
    }
    pub(super) fn cache_source_versions(
        &mut self,
        db: &Connection,
        table: &str,
        candidate_table: &str,
        name: &str,
    ) -> Result<(), String> {
        if !matches!(table, "ai_source_versions" | "ai_staged_versions") {
            return Err("Unsupported AI cache source-version format".into());
        }
        let size =
            "length(CAST(root AS BLOB))+length(CAST(path AS BLOB))+length(CAST(version AS BLOB))";
        let mut statement = db.prepare(&format!("SELECT {size},CASE WHEN {size}<=?1 THEN root END,CASE WHEN {size}<=?1 THEN path END,CASE WHEN {size}<=?1 THEN version END FROM {table} ORDER BY root,path")).map_err(|_| "AI cache source-version schema is unsupported")?;
        let mut rows = statement
            .query([MAX_CACHE_ROW])
            .map_err(|_| "AI cache source-version snapshot is unavailable")?;
        let mut previous = None;
        while let Some(row) = rows
            .next()
            .map_err(|_| "AI cache source-version row is unavailable")?
        {
            let size: usize = row
                .get(0)
                .map_err(|_| "Invalid AI cache source-version size")?;
            self.library_row(
                size,
                MAX_CACHE_ROW,
                "AI cache source versions exceed the review byte budget",
            )?;
            let root: String = row
                .get(1)
                .map_err(|_| "Invalid AI cache source-version root")?;
            let path: String = row
                .get(2)
                .map_err(|_| "Invalid AI cache source-version path")?;
            let version: String = row.get(3).map_err(|_| "Invalid AI cache source version")?;
            label(&version, 256)?;
            if repeated(&mut previous, (root.clone(), path.clone())) {
                return Err("Duplicate AI cache source-version binding".into());
            }
            self.stream(
                &serde_json::to_vec(&(&root, &path, &version)).map_err(|e| e.to_string())?,
            )?;
            self.search_cache_candidate(&root, &path, candidate_table, None, name)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{selection, settings, ROOT};
    use super::*;
    use rusqlite::params;
    fn cache() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE semantic_embeddings(root TEXT,path TEXT,modified_unix INTEGER,model_sha256 TEXT,dimensions INTEGER,vector BLOB);CREATE TABLE ai_source_versions(root TEXT,path TEXT,version TEXT);CREATE TABLE ai_staged_versions(root TEXT,path TEXT,version TEXT)").unwrap();
        db
    }
    fn embedding(db: &Connection, root: &str, path: &str) {
        db.execute("INSERT INTO semantic_embeddings VALUES(?1,?2,10,'private-model-key',512,zeroblob(2048))", params![root, path]).unwrap();
    }
    fn review(
        settings: &Connection,
        cache: Option<&Connection>,
    ) -> Result<(Impact, String), String> {
        scan_with_stores(
            settings,
            Stores {
                image_cache: cache,
                ..Stores::default()
            },
            &selection(),
            &[None],
            &|| Ok(()),
        )
    }
    #[test]
    fn cache_and_both_binding_kinds_are_private_library_wide_lexical_candidates() {
        let settings = settings();
        let db = cache();
        // Neither folder nor source need exist; this scan must not open saved paths.
        embedding(&db, ROOT, &selection()[0].path);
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
        assert_eq!(refs.len(), 3);
        assert_eq!(refs.iter().map(|r| &r.id).collect::<HashSet<_>>().len(), 3);
        assert!(refs.iter().all(|r| r.workspace_id.is_none()
            && r.workspace_name.is_none()
            && r.id.len() == 64
            && r.revision.is_none()
            && r.history_id.is_none()
            && r.source_snapshot.is_none()));
        let json = serde_json::to_string(&refs).unwrap();
        for secret in ["private-version", "private-model-key", "vector"] {
            assert!(!json.contains(secret));
        }
        assert_eq!(changes, (settings.total_changes(), db.total_changes()));
    }
    #[test]
    fn unrelated_embedding_fields_and_payload_bytes_all_change_fingerprint() {
        for sql in [
            "UPDATE semantic_embeddings SET root='C:/Other',path='C:/Other/other.jpg'",
            "UPDATE semantic_embeddings SET path='C:/Media/different.jpg'",
            "UPDATE semantic_embeddings SET modified_unix=11",
            "UPDATE semantic_embeddings SET model_sha256='new-model'",
            "UPDATE semantic_embeddings SET vector=CAST(x'01'||substr(vector,2) AS BLOB)",
            "DELETE FROM semantic_embeddings",
        ] {
            let settings = settings();
            let db = cache();
            embedding(&db, ROOT, "C:/Media/other.jpg");
            let (before, stamp) = review(&settings, Some(&db)).unwrap();
            db.execute(sql, []).unwrap();
            let (after, next) = review(&settings, Some(&db)).unwrap();
            assert_ne!(stamp, next, "{sql}");
            assert_eq!(
                before.items[0].references.len(),
                after.items[0].references.len()
            );
        }
    }
    #[test]
    fn binding_values_paths_removals_and_table_presence_change_fingerprint() {
        for table in ["ai_source_versions", "ai_staged_versions"] {
            for update in [
                "SET version='changed'",
                "SET path='C:/Media/different.jpg'",
                "SET root='C:/Other',path='C:/Other/other.jpg'",
            ] {
                let settings = settings();
                let db = cache();
                db.execute(
                    &format!("INSERT INTO {table} VALUES(?1,?2,'old')"),
                    params![ROOT, selection()[0].path],
                )
                .unwrap();
                let stamp = review(&settings, Some(&db)).unwrap().1;
                db.execute(&format!("UPDATE {table} {update}"), []).unwrap();
                assert_ne!(stamp, review(&settings, Some(&db)).unwrap().1);
            }
            let settings = settings();
            let db = cache();
            let stamp = review(&settings, Some(&db)).unwrap().1;
            db.execute_batch(&format!("DROP TABLE {table}")).unwrap();
            assert_ne!(stamp, review(&settings, Some(&db)).unwrap().1);
        }
    }
    #[test]
    fn missing_legacy_empty_and_unavailable_stores_remain_distinct_without_migration() {
        let settings = settings();
        let db = cache();
        let unavailable = review(&settings, None).unwrap();
        let current = review(&settings, Some(&db)).unwrap();
        assert_ne!(unavailable.1, current.1);
        db.execute_batch("DROP TABLE ai_source_versions;DROP TABLE ai_staged_versions")
            .unwrap();
        embedding(&db, ROOT, &selection()[0].path);
        let (legacy, _) = review(&settings, Some(&db)).unwrap();
        assert!(legacy
            .limitations
            .iter()
            .any(|s| s.contains("ai_source_versions is unavailable")));
        assert!(legacy.items[0]
            .references
            .iter()
            .any(|r| r.kind == "ai_cache"));
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM sqlite_schema WHERE name='ai_source_versions'",
                [],
                |r| r.get::<_, usize>(0)
            )
            .unwrap(),
            0
        );
        assert!(unavailable
            .0
            .limitations
            .iter()
            .any(|s| s.contains("Image/video search cache store is unavailable")));
    }
    #[test]
    fn invalid_embedding_fields_types_duplicates_and_oversized_rows_refuse_review() {
        for sql in [
            "UPDATE semantic_embeddings SET dimensions=256",
            "UPDATE semantic_embeddings SET dimensions='invalid'",
            "UPDATE semantic_embeddings SET vector=zeroblob(2047)",
            "UPDATE semantic_embeddings SET vector='not a blob'",
            "UPDATE semantic_embeddings SET vector=zeroblob(20000)",
            "UPDATE semantic_embeddings SET modified_unix=-1",
            "UPDATE semantic_embeddings SET modified_unix=NULL",
            "UPDATE semantic_embeddings SET model_sha256=''",
            "UPDATE semantic_embeddings SET model_sha256=printf('%01025d',1)",
            "UPDATE semantic_embeddings SET path='C:/Media-old/photo.jpg'",
            "UPDATE semantic_embeddings SET root='relative'",
            "UPDATE semantic_embeddings SET path='C:/Media/../one.jpg'",
            "INSERT INTO semantic_embeddings SELECT * FROM semantic_embeddings",
        ] {
            let settings = settings();
            let db = cache();
            embedding(&db, ROOT, &selection()[0].path);
            db.execute(sql, []).unwrap();
            assert!(review(&settings, Some(&db)).is_err(), "{sql}");
        }
    }
    #[test]
    fn malformed_present_schemas_fail_instead_of_silently_skipping() {
        for table in [
            "semantic_embeddings",
            "ai_source_versions",
            "ai_staged_versions",
        ] {
            let settings = settings();
            let db = cache();
            db.execute_batch(&format!(
                "DROP TABLE {table};CREATE TABLE {table}(root TEXT,path TEXT)"
            ))
            .unwrap();
            assert!(review(&settings, Some(&db)).is_err());
        }
    }
    #[test]
    fn invalid_binding_values_and_duplicates_refuse_review() {
        for table in ["ai_source_versions", "ai_staged_versions"] {
            for sql in [
                "UPDATE {table} SET version=''",
                "UPDATE {table} SET version=NULL",
                "UPDATE {table} SET version=zeroblob(1)",
                "UPDATE {table} SET version=printf('%0257d',1)",
                "UPDATE {table} SET version=printf('%020000d',1)",
                "UPDATE {table} SET path='C:/Media-old/photo.jpg'",
                "INSERT INTO {table} SELECT * FROM {table}",
            ] {
                let settings = settings();
                let db = cache();
                db.execute(
                    &format!("INSERT INTO {table} VALUES(?1,?2,'old')"),
                    params![ROOT, selection()[0].path],
                )
                .unwrap();
                db.execute(&sql.replace("{table}", table), []).unwrap();
                assert!(review(&settings, Some(&db)).is_err(), "{sql}");
            }
        }
    }
    #[test]
    fn cache_rows_for_other_files_stream_within_their_own_limits() {
        let settings = settings();
        let db = cache();
        for i in 0..1001 {
            embedding(&db, ROOT, &format!("{ROOT}/other-{i}.jpg"));
        }
        assert!(review(&settings, Some(&db)).is_ok());
        db.execute(
            "INSERT INTO semantic_embeddings SELECT * FROM semantic_embeddings WHERE path LIKE '%other-999.jpg'",
            [],
        )
        .unwrap();
        assert!(review(&settings, Some(&db))
            .unwrap_err()
            .contains("duplicated"));
        let db = cache();
        embedding(&db, ROOT, &selection()[0].path);
        let mut scan = Scan {
            remaining: MAX_BYTES,
            references: 0,
            documents: 0,
            library_rows: 0,
            library_bytes: MAX_LIBRARY_BYTES,
            roots: 0,
            paths: 0,
            workspaces: 0,
            names: BTreeMap::new(),
            stamp: Sha256::new(),
            content: vec![None],
            xmp_paths: BTreeMap::new(),
            keys: vec![PathKeys::new(&selection()[0].path, &[]).unwrap()],
            check: &|| Ok(()),
            report: Impact {
                complete: false,
                items: vec![Item {
                    root: ROOT.into(),
                    path: selection()[0].path.clone(),
                    references: vec![],
                }],
                limitations: vec![],
            },
        };
        assert!(scan
            .image_cache_references(&db)
            .unwrap_err()
            .contains("budget"));
        scan.library_bytes = 0;
        scan.references = MAX_REFERENCES;
        assert!(scan
            .image_cache_references(&db)
            .unwrap_err()
            .contains("256 candidates"));
        scan.references = 0;
        scan.documents = MAX_DOCUMENTS;
        assert!(scan.image_cache_references(&db).is_ok());
        scan.library_rows = MAX_LIBRARY_ROWS;
        assert!(scan
            .image_cache_references(&db)
            .unwrap_err()
            .contains("row review limit"));
    }
    #[test]
    fn cancellation_is_checked_while_scanning_cache_rows_and_candidates() {
        use std::cell::Cell;
        let settings = settings();
        let db = cache();
        embedding(&db, ROOT, &selection()[0].path);
        let count = Cell::new(0);
        scan_with_stores(
            &settings,
            Stores {
                image_cache: Some(&db),
                ..Stores::default()
            },
            &selection(),
            &[None],
            &|| {
                count.set(count.get() + 1);
                Ok(())
            },
        )
        .unwrap();
        for stop in 1..=count.get() {
            let at = Cell::new(0);
            let result = scan_with_stores(
                &settings,
                Stores {
                    image_cache: Some(&db),
                    ..Stores::default()
                },
                &selection(),
                &[None],
                &|| {
                    at.set(at.get() + 1);
                    if at.get() == stop {
                        Err("cancelled fixture".into())
                    } else {
                        Ok(())
                    }
                },
            );
            assert_eq!(result.unwrap_err(), "cancelled fixture");
        }
    }

    #[test]
    fn legacy_and_gemma_cache_changes_are_observed_without_mutating_either_store() {
        let settings = settings();
        let legacy = cache();
        let gemma = cache();
        embedding(&legacy, ROOT, &selection()[0].path);
        embedding(&gemma, ROOT, &selection()[0].path);
        let review = || {
            scan_with_stores(
                &settings,
                Stores {
                    image_cache: Some(&legacy),
                    gemma_cache: Some(&gemma),
                    ..Stores::default()
                },
                &selection(),
                &[None],
                &|| Ok(()),
            )
            .unwrap()
        };
        let stamp = review().1;
        let legacy_changes = legacy.total_changes();
        let gemma_changes = gemma.total_changes();
        review();
        assert_eq!(legacy.total_changes(), legacy_changes);
        assert_eq!(gemma.total_changes(), gemma_changes);
        gemma
            .execute(
                "UPDATE semantic_embeddings SET model_sha256='gemma-changed'",
                [],
            )
            .unwrap();
        assert_ne!(stamp, review().1);
        assert_eq!(legacy.total_changes(), legacy_changes);
        let stamp = review().1;
        legacy
            .execute(
                "UPDATE semantic_embeddings SET model_sha256='legacy-changed'",
                [],
            )
            .unwrap();
        assert_ne!(stamp, review().1);
    }
}
