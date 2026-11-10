//! Saved OCR metadata only: no recognition, model loading or recorded media opens.
use super::*;
const MAX_OCR_ROW: usize = 256 * 1024;
const MAX_OCR_TEXT: usize = 64 * 1024;
const MAX_OCR_REGIONS: usize = 128 * 1024;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedOcrRegion {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    text: String,
    confidence: f64,
}

fn validate_ocr_payload(text: &str, raw: &str) -> Result<(), String> {
    if text.len() > MAX_OCR_TEXT || raw.len() > MAX_OCR_REGIONS {
        return Err("Text-recognition payload exceeds the review bounds".into());
    }
    let regions: Vec<SavedOcrRegion> =
        serde_json::from_str(raw).map_err(|_| "Saved text-recognition regions need repair")?;
    // The writer stores pixel coordinates, not normalized image fractions.
    if regions.len() > 64
        || regions.iter().any(|r| {
            ![r.x, r.y, r.width, r.height, r.confidence]
                .iter()
                .all(|v| v.is_finite())
                || r.x < 0.0
                || r.y < 0.0
                || r.width <= 0.0
                || r.height <= 0.0
                || !(0.0..=1.0).contains(&r.confidence)
                || r.text.len() > 4096
        })
    {
        return Err("Saved text-recognition region metadata is invalid or unsupported".into());
    }
    if regions
        .iter()
        .map(|r| r.text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
        != text
    {
        return Err("Saved text-recognition text and regions disagree".into());
    }
    Ok(())
}
impl Scan<'_> {
    pub(super) fn ocr_cache_references(&mut self, db: &Connection) -> Result<(), String> {
        self.record(b"available")?;
        self.note("Saved text-recognition results and source-version bindings are library-wide lexical candidates, not current recognition results, live-worker state, content identity or media ownership");
        self.note("Recognized text, region contents, model keys and source versions are fingerprinted locally and are not included in candidate responses");
        if self.table_present(db, "ocr_index")? {
            self.ocr_result_rows(db)?;
        }
        for (table, candidate_table, name) in [
            (
                "ai_source_versions",
                "ocr.ai_source_versions",
                "Saved text-recognition source binding",
            ),
            (
                "ai_staged_versions",
                "ocr.ai_staged_versions",
                "Saved text-recognition staged source binding",
            ),
        ] {
            if self.table_present(db, table)? {
                self.cache_source_versions(db, table, candidate_table, name)?;
            }
        }
        Ok(())
    }
    fn ocr_result_rows(&mut self, db: &Connection) -> Result<(), String> {
        let columns = [
            "root",
            "path",
            "modified_unix",
            "detector_key",
            "recognizer_key",
            "text",
            "regions_json",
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
                "SELECT {size},{fields} FROM ocr_index ORDER BY root,path LIMIT 1001"
            ))
            .map_err(|_| "Text-recognition cache schema is unsupported")?;
        let mut rows = statement
            .query([MAX_OCR_ROW])
            .map_err(|_| "Text-recognition cache snapshot is unavailable")?;
        let mut seen = HashSet::new();
        while let Some(row) = rows
            .next()
            .map_err(|_| "Text-recognition cache row is unavailable")?
        {
            self.entry()?;
            let size: usize = row
                .get(0)
                .map_err(|_| "Invalid text-recognition row size")?;
            if size > MAX_OCR_ROW || size > self.remaining {
                return Err("Text-recognition cache exceeds the review byte budget".into());
            }
            let root: String = row.get(1).map_err(|_| "Invalid text-recognition root")?;
            let path: String = row.get(2).map_err(|_| "Invalid text-recognition path")?;
            let modified: i64 = row
                .get(3)
                .map_err(|_| "Invalid text-recognition timestamp")?;
            let detector: String = row
                .get(4)
                .map_err(|_| "Invalid text-recognition detector policy")?;
            let recognizer: String = row
                .get(5)
                .map_err(|_| "Invalid text-recognition recognizer policy")?;
            let text: String = row.get(6).map_err(|_| "Invalid recognized text")?;
            let regions: String = row.get(7).map_err(|_| "Invalid text-recognition regions")?;
            label(&detector, 1024)?;
            label(&recognizer, 1024)?;
            if modified < 0 || !seen.insert((root.clone(), path.clone())) {
                return Err("Text-recognition metadata is invalid or duplicated".into());
            }
            validate_ocr_payload(&text, &regions)?;
            self.record(
                &serde_json::to_vec(&(&root, &path, modified, &detector, &recognizer))
                    .map_err(|e| e.to_string())?,
            )?;
            self.record(text.as_bytes())?;
            self.record(regions.as_bytes())?;
            self.search_cache_candidate(
                &root,
                &path,
                "ocr.ocr_index",
                None,
                "Saved text-recognition result",
            )?;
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
        db.execute_batch("CREATE TABLE ocr_index(root TEXT,path TEXT,modified_unix INTEGER,detector_key TEXT,recognizer_key TEXT,text TEXT,regions_json TEXT);CREATE TABLE ai_source_versions(root TEXT,path TEXT,version TEXT);CREATE TABLE ai_staged_versions(root TEXT,path TEXT,version TEXT)").unwrap();
        db
    }
    fn region(text: &str) -> serde_json::Value {
        serde_json::json!({"x":1000.0,"y":2000.0,"width":320.0,"height":48.0,"text":text,"confidence":0.9})
    }
    fn insert(db: &Connection, path: &str) {
        db.execute("INSERT INTO ocr_index VALUES(?1,?2,10,'private-detector','private-recognizer','private recognized text',?3)", params![ROOT,path,serde_json::json!([region("private recognized text")]).to_string()]).unwrap();
    }
    fn review(settings: &Connection, db: Option<&Connection>) -> Result<(Impact, String), String> {
        scan_with_stores(
            settings,
            Stores {
                ocr_cache: db,
                ..Default::default()
            },
            &selection(),
            &[None],
            &|| Ok(()),
        )
    }
    #[test]
    fn ocr_results_and_bindings_are_private_library_wide_lexical_candidates() {
        let settings = settings();
        let db = cache();
        insert(&db, &selection()[0].path);
        for table in ["ai_source_versions", "ai_staged_versions"] {
            db.execute(
                &format!("INSERT INTO {table} VALUES(?1,?2,'private-source-version')"),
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
            && r.revision.is_none()
            && r.history_id.is_none()
            && r.source_snapshot.is_none()));
        let json = serde_json::to_string(&impact).unwrap();
        for secret in [
            "private recognized text",
            "private-detector",
            "private-recognizer",
            "private-source-version",
        ] {
            assert!(!json.contains(secret));
        }
        assert_eq!(changes, (settings.total_changes(), db.total_changes()));
    }
    #[test]
    fn identical_search_and_ocr_binding_keys_keep_distinct_store_ids() {
        let settings = settings();
        let db = cache();
        let image = cache();
        for table in ["ai_source_versions", "ai_staged_versions"] {
            for store in [&db, &image] {
                store
                    .execute(
                        &format!("INSERT INTO {table} VALUES(?1,?2,'fixture')"),
                        params![ROOT, selection()[0].path],
                    )
                    .unwrap();
            }
        }
        let (impact, _) = scan_with_stores(
            &settings,
            Stores {
                image_cache: Some(&image),
                ocr_cache: Some(&db),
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
        assert_eq!(refs.len(), 4);
        assert_eq!(refs.iter().map(|r| &r.id).collect::<HashSet<_>>().len(), 4);
    }
    #[test]
    fn every_saved_ocr_field_and_raw_json_change_invalidates_unrelated_rows() {
        for update in [
            "root='C:/Other',path='C:/Other/other.jpg'",
            "path='C:/Media/different.jpg'",
            "modified_unix=11",
            "detector_key='different-detector'",
            "recognizer_key='different-recognizer'",
            "regions_json=' '||regions_json",
        ] {
            let settings = settings();
            let db = cache();
            insert(&db, "C:/Media/unrelated.jpg");
            let stamp = review(&settings, Some(&db)).unwrap().1;
            db.execute(&format!("UPDATE ocr_index SET {update}"), [])
                .unwrap();
            assert_ne!(stamp, review(&settings, Some(&db)).unwrap().1, "{update}");
        }
        for field in ["x", "y", "width", "height", "confidence", "text"] {
            let settings = settings();
            let db = cache();
            insert(&db, "C:/Media/unrelated.jpg");
            let stamp = review(&settings, Some(&db)).unwrap().1;
            let mut value = region("private recognized text");
            value[field] = if field == "text" {
                serde_json::json!("changed text")
            } else if field == "confidence" {
                serde_json::json!(0.8)
            } else {
                serde_json::json!(7.0)
            };
            db.execute(
                "UPDATE ocr_index SET text=?1,regions_json=?2",
                params![
                    value["text"].as_str().unwrap(),
                    serde_json::json!([value]).to_string()
                ],
            )
            .unwrap();
            assert_ne!(stamp, review(&settings, Some(&db)).unwrap().1, "{field}");
        }
    }
    #[test]
    fn store_table_and_record_presence_changes_are_distinct_without_migration() {
        let settings = settings();
        let db = cache();
        let unavailable = review(&settings, None).unwrap();
        let empty = review(&settings, Some(&db)).unwrap().1;
        assert_ne!(unavailable.1, empty);
        assert!(unavailable
            .0
            .limitations
            .iter()
            .any(|s| s.contains("Text-recognition cache store is unavailable")));
        insert(&db, &selection()[0].path);
        let filled = review(&settings, Some(&db)).unwrap().1;
        assert_ne!(empty, filled);
        db.execute("DELETE FROM ocr_index", []).unwrap();
        assert_eq!(empty, review(&settings, Some(&db)).unwrap().1);
        for table in ["ocr_index", "ai_source_versions", "ai_staged_versions"] {
            let stamp = review(&settings, Some(&db)).unwrap().1;
            db.execute_batch(&format!("DROP TABLE {table}")).unwrap();
            let (impact, next) = review(&settings, Some(&db)).unwrap();
            assert_ne!(stamp, next);
            assert!(impact
                .limitations
                .iter()
                .any(|s| s.contains(&format!("{table} is unavailable"))));
            assert_eq!(
                db.query_row(
                    "SELECT count(*) FROM sqlite_schema WHERE name=?1",
                    [table],
                    |r| r.get::<_, usize>(0)
                )
                .unwrap(),
                0
            );
        }
    }
    #[test]
    fn malformed_present_ocr_schemas_fail_without_repair() {
        for table in ["ocr_index", "ai_source_versions", "ai_staged_versions"] {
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
    fn invalid_ocr_types_paths_sizes_and_duplicates_refuse_review() {
        for update in [
            "modified_unix=-1",
            "modified_unix='bad'",
            "modified_unix=NULL",
            "root='relative'",
            "path='C:/Media-old/one.jpg'",
            "path='C:/Media/../one.jpg'",
            "path=NULL",
            "detector_key=''",
            "recognizer_key=printf('%01025d',1)",
            "text=zeroblob(10)",
            "text=NULL",
            "text=printf('%0300000d',1)",
            "regions_json=zeroblob(10)",
            "regions_json=NULL",
            "regions_json=printf('%0300000d',1)",
        ] {
            let settings = settings();
            let db = cache();
            insert(&db, &selection()[0].path);
            db.execute(&format!("UPDATE ocr_index SET {update}"), [])
                .unwrap();
            assert!(review(&settings, Some(&db)).is_err(), "{update}");
        }
        let settings = settings();
        let db = cache();
        insert(&db, &selection()[0].path);
        db.execute("INSERT INTO ocr_index SELECT * FROM ocr_index", [])
            .unwrap();
        assert!(review(&settings, Some(&db))
            .unwrap_err()
            .contains("duplicated"));
    }
    #[test]
    fn region_schema_geometry_probability_and_consistency_are_checked_without_text_disclosure() {
        for raw in ["{}","null","[null]","[{}]","not-json","[{\"x\":0,\"x\":1,\"y\":0,\"width\":1,\"height\":1,\"text\":\"secret\",\"confidence\":0.5}]"] { assert!(validate_ocr_payload("secret",raw).is_err()); }
        for (field, value) in [
            ("x", serde_json::json!(-1)),
            ("y", serde_json::json!(-1)),
            ("width", serde_json::json!(0)),
            ("height", serde_json::json!(-1)),
            ("confidence", serde_json::json!(1.01)),
            ("confidence", serde_json::json!(-0.01)),
            ("text", serde_json::json!("mismatch")),
            ("new_field", serde_json::json!(1)),
        ] {
            let mut r = region("secret");
            r[field] = value;
            let error =
                validate_ocr_payload("secret", &serde_json::json!([r]).to_string()).unwrap_err();
            assert!(!error.contains("secret"));
        }
        let raw = serde_json::json!([region("secret")])
            .to_string()
            .replace("1000.0", "1e999");
        assert!(validate_ocr_payload("secret", &raw).is_err());
        assert!(
            validate_ocr_payload("", &serde_json::to_string(&vec![region(""); 65]).unwrap())
                .is_err()
        );
        assert!(validate_ocr_payload(
            &"x".repeat(4097),
            &serde_json::json!([region(&"x".repeat(4097))]).to_string()
        )
        .is_err());
    }
    #[test]
    fn empty_unicode_multiline_pixel_coordinates_and_maximum_region_count_are_valid() {
        validate_ocr_payload("", "[]").unwrap();
        validate_ocr_payload(
            "café\n東京",
            &serde_json::json!([region("café\n東京")]).to_string(),
        )
        .unwrap();
        let text = "x".repeat(1023);
        let regions = vec![region(&text); 64];
        let joined = vec![text; 64].join("\n");
        assert_eq!(joined.len(), 65535);
        validate_ocr_payload(&joined, &serde_json::to_string(&regions).unwrap()).unwrap();
        let raw = format!("{}[]", " ".repeat(MAX_OCR_REGIONS - 2));
        validate_ocr_payload("", &raw).unwrap();
        assert!(validate_ocr_payload("", &format!(" {raw}")).is_err());
        assert!(validate_ocr_payload(&"x".repeat(MAX_OCR_TEXT + 1), "[]").is_err());
    }
    #[test]
    fn ocr_bindings_share_freshness_and_validation_without_foreign_store_ids() {
        for table in ["ai_source_versions", "ai_staged_versions"] {
            for update in [
                "version='changed'",
                "root='C:/Other',path='C:/Other/other.jpg'",
                "path='C:/Media/other.jpg'",
            ] {
                let settings = settings();
                let db = cache();
                db.execute(
                    &format!("INSERT INTO {table} VALUES(?1,?2,'old')"),
                    params![ROOT, selection()[0].path],
                )
                .unwrap();
                let stamp = review(&settings, Some(&db)).unwrap().1;
                db.execute(&format!("UPDATE {table} SET {update}"), [])
                    .unwrap();
                assert_ne!(stamp, review(&settings, Some(&db)).unwrap().1);
            }
            for version in ["", &"v".repeat(257)] {
                let settings = settings();
                let db = cache();
                db.execute(
                    &format!("INSERT INTO {table} VALUES(?1,?2,?3)"),
                    params![ROOT, selection()[0].path, version],
                )
                .unwrap();
                assert!(review(&settings, Some(&db)).is_err());
            }
        }
    }
    #[test]
    fn ocr_rows_and_payloads_share_record_byte_and_candidate_budgets() {
        let settings = settings();
        let db = cache();
        insert(&db, &selection()[0].path);
        for i in 0..1000 {
            db.execute(
                "INSERT INTO ai_source_versions VALUES(?1,?2,'v')",
                params![ROOT, format!("{ROOT}/{i}.jpg")],
            )
            .unwrap();
        }
        assert!(review(&settings, Some(&db))
            .unwrap_err()
            .contains("1000 saved records"));
        let db = cache();
        let raw = format!("{}[]", " ".repeat(MAX_OCR_REGIONS - 2));
        for i in 0..70 {
            db.execute(
                "INSERT INTO ocr_index VALUES(?1,?2,1,'d','r','',?3)",
                params![ROOT, format!("{ROOT}/{i}.jpg"), raw],
            )
            .unwrap();
        }
        assert!(review(&settings, Some(&db)).unwrap_err().contains("budget"));
        let image = Connection::open_in_memory().unwrap();
        crate::video_semantic::initialize(&image).unwrap();
        for i in 0..256 {
            image
                .execute(
                    "INSERT INTO video_frames VALUES(?1,?2,1,1,'model',?3,zeroblob(2048))",
                    params![ROOT, selection()[0].path, f64::from(i) / 10.0],
                )
                .unwrap();
        }
        let db = cache();
        insert(&db, &selection()[0].path);
        assert!(scan_with_stores(
            &settings,
            Stores {
                image_cache: Some(&image),
                ocr_cache: Some(&db),
                ..Default::default()
            },
            &selection(),
            &[None],
            &|| Ok(())
        )
        .unwrap_err()
        .contains("256 candidates"));
    }
    #[test]
    fn cancellation_brackets_ocr_rows_payloads_and_candidates() {
        use std::cell::Cell;
        let settings = settings();
        let db = cache();
        insert(&db, &selection()[0].path);
        let count = Cell::new(0);
        let run = |check: &dyn Fn() -> Result<(), String>| {
            scan_with_stores(
                &settings,
                Stores {
                    ocr_cache: Some(&db),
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
                        Err("OCR fixture cancelled".into())
                    } else {
                        Ok(())
                    }
                })
                .unwrap_err(),
                "OCR fixture cancelled"
            );
        }
    }
}
