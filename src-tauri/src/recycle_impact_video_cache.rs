//! Bounded existing video cache records; never decode frames or resume inference.
use super::*;
const MAX_VIDEO_ROW: usize = 16 * 1024;
#[derive(Clone, Copy)]
enum Format {
    Index,
    Frame,
    Work,
}
impl Format {
    fn table(self) -> &'static str {
        match self {
            Self::Index => "video_index_state",
            Self::Frame => "video_frames",
            Self::Work => "video_frame_work",
        }
    }
    fn columns(self) -> &'static [&'static str] {
        match self {
            Self::Index => &["root", "path", "modified", "bytes", "model"],
            Self::Frame => &[
                "root", "path", "modified", "bytes", "model", "seconds", "vector",
            ],
            Self::Work => &[
                "root", "path", "modified", "bytes", "model", "idx", "seconds", "hash", "r", "g",
                "b", "vector",
            ],
        }
    }
    fn order(self) -> &'static str {
        match self {
            Self::Index => "root,path",
            Self::Frame => "root,path,seconds",
            Self::Work => "root,path,idx",
        }
    }
}
impl Scan<'_> {
    pub(super) fn video_cache_references(&mut self, db: &Connection) -> Result<(), String> {
        self.note("Saved video index, frame and intermediate work records are library-wide lexical candidates, not current playable/searchable results, live-worker state or media ownership");
        self.note("Video sample signatures and bounded embedding bytes are fingerprinted locally, not returned as recognition results; intermediate samples may have no embedding");
        for format in [Format::Index, Format::Frame, Format::Work] {
            if self.table_present(db, format.table())? {
                self.video_cache_rows(db, format)?;
            }
        }
        Ok(())
    }
    fn video_cache_rows(&mut self, db: &Connection, format: Format) -> Result<(), String> {
        // All SQL identifiers come from the closed internal format enum.
        let columns = format.columns();
        let size = columns
            .iter()
            .map(|column| {
                let length = format!("length(CAST({column} AS BLOB))");
                if matches!(format, Format::Work) && *column == "vector" {
                    format!("coalesce({length},0)")
                } else {
                    length
                }
            })
            .collect::<Vec<_>>()
            .join("+");
        let fields = columns
            .iter()
            .map(|c| format!("CASE WHEN {size}<=?1 THEN {c} END"))
            .collect::<Vec<_>>()
            .join(",");
        let mut statement = db
            .prepare(&format!(
                "SELECT {size},{fields} FROM {} ORDER BY {} LIMIT 1001",
                format.table(),
                format.order()
            ))
            .map_err(|_| "Video search cache schema is unsupported")?;
        let mut rows = statement
            .query([MAX_VIDEO_ROW])
            .map_err(|_| "Video search cache snapshot is unavailable")?;
        let mut seen = HashSet::new();
        while let Some(row) = rows
            .next()
            .map_err(|_| "Video search cache row is unavailable")?
        {
            self.entry()?;
            let size: usize = row.get(0).map_err(|_| "Invalid video cache row size")?;
            if size > MAX_VIDEO_ROW || size > self.remaining {
                return Err("Video search cache exceeds the review byte budget".into());
            }
            let root: String = row.get(1).map_err(|_| "Invalid video cache root")?;
            let path: String = row.get(2).map_err(|_| "Invalid video cache path")?;
            let modified: i64 = row.get(3).map_err(|_| "Invalid video cache timestamp")?;
            let bytes: i64 = row
                .get(4)
                .map_err(|_| "Invalid video cache source length")?;
            let model: String = row.get(5).map_err(|_| "Invalid video cache model policy")?;
            label(&model, 1024)?;
            if modified < 0 || bytes < 0 {
                return Err("Invalid saved video cache source metadata".into());
            }
            self.record(
                &serde_json::to_vec(&(&root, &path, modified, bytes, &model))
                    .map_err(|e| e.to_string())?,
            )?;
            let (record_key, name) = match format {
                Format::Index => (None, "Saved video search index record".into()),
                Format::Frame => {
                    let seconds = video_seconds(row, 6)?;
                    let vector: Vec<u8> = row
                        .get(7)
                        .map_err(|_| "Invalid saved video frame embedding")?;
                    video_vector(&vector)?;
                    self.record(&seconds.to_bits().to_le_bytes())?;
                    self.record(&vector)?;
                    (
                        Some(video_time_key(seconds)),
                        format!("Saved video search frame — {seconds:.3} s"),
                    )
                }
                Format::Work => {
                    let index: i64 = row.get(6).map_err(|_| "Invalid saved video sample index")?;
                    let seconds = video_seconds(row, 7)?;
                    // The signature is a u64 persisted as an i64 bit pattern; negative values are valid.
                    let hash: i64 = row
                        .get(8)
                        .map_err(|_| "Invalid saved video sample signature")?;
                    let red: i64 = row.get(9).map_err(|_| "Invalid saved video sample color")?;
                    let green: i64 = row
                        .get(10)
                        .map_err(|_| "Invalid saved video sample color")?;
                    let blue: i64 = row
                        .get(11)
                        .map_err(|_| "Invalid saved video sample color")?;
                    let vector: Option<Vec<u8>> = row
                        .get(12)
                        .map_err(|_| "Invalid saved video sample embedding")?;
                    if !(0..48).contains(&index)
                        || [red, green, blue].iter().any(|c| !(0..=255).contains(c))
                    {
                        return Err("Invalid saved video sample metadata".into());
                    }
                    self.record(
                        &serde_json::to_vec(&(index, seconds.to_bits(), hash, red, green, blue))
                            .map_err(|e| e.to_string())?,
                    )?;
                    let detail = if let Some(vector) = vector {
                        video_vector(&vector)?;
                        self.record(b"embedding present")?;
                        self.record(&vector)?;
                        "embedding recorded"
                    } else {
                        self.record(b"embedding absent")?;
                        "no embedding recorded"
                    };
                    (
                        Some(index.to_string()),
                        format!(
                            "Saved video search sample {} — {seconds:.3} s ({detail})",
                            index + 1
                        ),
                    )
                }
            };
            if !seen.insert((root.clone(), path.clone(), record_key.clone())) {
                return Err("Duplicate saved video cache record".into());
            }
            self.search_cache_candidate(
                &root,
                &path,
                format.table(),
                record_key.as_deref(),
                &name,
            )?;
        }
        Ok(())
    }
}
fn video_seconds(row: &rusqlite::Row<'_>, index: usize) -> Result<f64, String> {
    let seconds: f64 = row
        .get(index)
        .map_err(|_| "Invalid saved video sample time")?;
    if !seconds.is_finite() || !(0.0..=7200.0).contains(&seconds) {
        return Err("Unsupported saved video sample time".into());
    }
    Ok(seconds)
}
fn video_time_key(seconds: f64) -> String {
    // SQLite's natural key treats positive and negative zero as the same time.
    format!(
        "{:016x}",
        if seconds == 0.0 { 0 } else { seconds.to_bits() }
    )
}
fn video_vector(vector: &[u8]) -> Result<(), String> {
    if vector.len() != 2048 {
        return Err("Unsupported saved video embedding layout".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::tests::{selection, settings, ROOT};
    use super::*;
    use rusqlite::params;
    fn selected() -> Vec<Selection> {
        let mut selected = selection();
        selected[0].path = format!("{ROOT}\\one.mp4");
        selected
    }
    fn cache() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE video_index_state(root TEXT,path TEXT,modified INTEGER,bytes INTEGER,model TEXT);CREATE TABLE video_frames(root TEXT,path TEXT,modified INTEGER,bytes INTEGER,model TEXT,seconds REAL,vector BLOB);CREATE TABLE video_frame_work(root TEXT,path TEXT,modified INTEGER,bytes INTEGER,model TEXT,idx INTEGER,seconds REAL,hash INTEGER,r INTEGER,g INTEGER,b INTEGER,vector BLOB)").unwrap();
        db
    }
    fn insert(db: &Connection, table: &str, path: &str) {
        let extra = match table {
            "video_index_state" => "",
            "video_frames" => ",1.25,zeroblob(2048)",
            "video_frame_work" => ",0,1.25,-9223372036854775808,0,127,255,zeroblob(2048)",
            _ => panic!("Unknown fixture format"),
        };
        db.execute(
            &format!("INSERT INTO {table} VALUES(?1,?2,10,100,'private-video-model'{extra})"),
            params![ROOT, path],
        )
        .unwrap();
    }
    fn review(settings: &Connection, db: &Connection) -> Result<(Impact, String), String> {
        scan_with_stores(
            settings,
            Stores {
                image_cache: Some(db),
                ..Stores::default()
            },
            &selected(),
            &[None],
            &|| Ok(()),
        )
    }
    #[test]
    fn video_rows_are_distinct_private_library_wide_lexical_candidates() {
        let settings = settings();
        let db = cache();
        for format in [Format::Index, Format::Frame, Format::Work] {
            insert(&db, format.table(), &selected()[0].path);
        }
        db.execute("INSERT INTO video_frames SELECT root,path,modified,bytes,model,2.5,vector FROM video_frames", []).unwrap();
        db.execute("INSERT INTO video_frame_work SELECT root,path,modified,bytes,model,1,2.5,hash,r,g,b,NULL FROM video_frame_work", []).unwrap();
        let changes = (settings.total_changes(), db.total_changes());
        let (impact, _) = review(&settings, &db).unwrap();
        assert!(!impact.complete);
        let refs = impact.items[0]
            .references
            .iter()
            .filter(|r| r.kind == "ai_cache")
            .collect::<Vec<_>>();
        assert_eq!(refs.len(), 5);
        assert_eq!(refs.iter().map(|r| &r.id).collect::<HashSet<_>>().len(), 5);
        assert!(refs.iter().all(|r| r.workspace_id.is_none()
            && r.workspace_name.is_none()
            && r.id.len() == 64
            && r.revision.is_none()
            && r.history_id.is_none()
            && r.source_snapshot.is_none()));
        assert!(refs
            .iter()
            .any(|r| r.name == "Saved video search frame — 1.250 s"));
        assert!(refs
            .iter()
            .any(|r| r.name.ends_with("(no embedding recorded)")));
        let json = serde_json::to_string(&refs).unwrap();
        for secret in ["private-video-model", "vector", "-9223372036854775808"] {
            assert!(!json.contains(secret));
        }
        assert_eq!(changes, (settings.total_changes(), db.total_changes()));
    }
    #[test]
    fn all_saved_video_fields_and_payload_bytes_invalidate_unrelated_row_snapshots() {
        let base = [
            "root='C:/Other',path='C:/Other/other.mp4'",
            "path='C:/Media/different.mp4'",
            "modified=11",
            "bytes=101",
            "model='changed-model'",
        ];
        for (table, extra) in [
            ("video_index_state", &[][..]),
            (
                "video_frames",
                &[
                    "seconds=2.5",
                    "vector=CAST(x'01'||substr(vector,2) AS BLOB)",
                ][..],
            ),
            (
                "video_frame_work",
                &[
                    "idx=1",
                    "seconds=2.5",
                    "hash=0",
                    "r=1",
                    "g=128",
                    "b=254",
                    "vector=CAST(x'01'||substr(vector,2) AS BLOB)",
                    "vector=NULL",
                ][..],
            ),
        ] {
            for update in base.iter().chain(extra.iter()) {
                let settings = settings();
                let db = cache();
                insert(&db, table, "C:/Media/unrelated.mp4");
                let (before, stamp) = review(&settings, &db).unwrap();
                db.execute(&format!("UPDATE {table} SET {update}"), [])
                    .unwrap();
                let (after, next) = review(&settings, &db).unwrap();
                assert_ne!(stamp, next, "{table}: {update}");
                assert_eq!(
                    before.items[0].references.len(),
                    after.items[0].references.len()
                );
            }
        }
    }
    #[test]
    fn video_row_additions_removals_and_table_presence_have_distinct_fingerprints() {
        for table in ["video_index_state", "video_frames", "video_frame_work"] {
            let settings = settings();
            let db = cache();
            let empty = review(&settings, &db).unwrap().1;
            insert(&db, table, &selected()[0].path);
            let filled = review(&settings, &db).unwrap().1;
            assert_ne!(empty, filled);
            db.execute(&format!("DELETE FROM {table}"), []).unwrap();
            assert_eq!(empty, review(&settings, &db).unwrap().1);
            db.execute_batch(&format!("DROP TABLE {table}")).unwrap();
            let (impact, missing) = review(&settings, &db).unwrap();
            assert_ne!(empty, missing);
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
    fn malformed_present_video_schemas_fail_without_repair() {
        for table in ["video_index_state", "video_frames", "video_frame_work"] {
            let settings = settings();
            let db = cache();
            db.execute_batch(&format!(
                "DROP TABLE {table};CREATE TABLE {table}(root TEXT,path TEXT)"
            ))
            .unwrap();
            assert!(review(&settings, &db).is_err());
        }
    }
    #[test]
    fn invalid_common_video_types_paths_and_lengths_refuse_review() {
        for table in ["video_index_state", "video_frames", "video_frame_work"] {
            for update in [
                "modified=-1",
                "modified='bad'",
                "modified=NULL",
                "bytes=-1",
                "bytes='bad'",
                "model=''",
                "model=printf('%01025d',1)",
                "model=printf('%020000d',1)",
                "root='relative'",
                "path='C:/Media-old/one.mp4'",
                "path='C:/Media/../one.mp4'",
                "path=NULL",
            ] {
                let settings = settings();
                let db = cache();
                insert(&db, table, &selected()[0].path);
                db.execute(&format!("UPDATE {table} SET {update}"), [])
                    .unwrap();
                assert!(review(&settings, &db).is_err(), "{table}: {update}");
            }
        }
    }
    #[test]
    fn invalid_times_and_nonnullable_published_embeddings_refuse_review() {
        for table in ["video_frames", "video_frame_work"] {
            for update in [
                "seconds=-0.01",
                "seconds=7200.01",
                "seconds=1e999",
                "seconds='bad'",
                "seconds=NULL",
                "vector='not a blob'",
                "vector=zeroblob(2047)",
                "vector=zeroblob(16385)",
            ] {
                let settings = settings();
                let db = cache();
                insert(&db, table, &selected()[0].path);
                db.execute(&format!("UPDATE {table} SET {update}"), [])
                    .unwrap();
                assert!(review(&settings, &db).is_err(), "{table}: {update}");
            }
        }
        let settings = settings();
        let db = cache();
        insert(&db, "video_frames", &selected()[0].path);
        db.execute("UPDATE video_frames SET vector=NULL", [])
            .unwrap();
        assert!(review(&settings, &db).is_err());
    }
    #[test]
    fn skipped_samples_boundaries_and_signed_signature_bit_patterns_are_preserved() {
        for (index, seconds, hash) in [(0, 0.0, i64::MIN), (47, 7200.0, i64::MAX), (1, -0.0, -1)] {
            let settings = settings();
            let db = cache();
            insert(&db, "video_frame_work", &selected()[0].path);
            db.execute(
                "UPDATE video_frame_work SET idx=?1,seconds=?2,hash=?3,vector=NULL",
                params![index, seconds, hash],
            )
            .unwrap();
            let (impact, _) = review(&settings, &db).unwrap();
            assert!(impact.items[0]
                .references
                .iter()
                .any(|r| r.name.ends_with("(no embedding recorded)")));
        }
        assert_eq!(video_time_key(0.0), video_time_key(-0.0));
    }
    #[test]
    fn invalid_intermediate_sample_metadata_refuses_review() {
        for update in [
            "idx=-1",
            "idx=48",
            "idx=0.5",
            "idx=NULL",
            "hash='bad'",
            "hash=NULL",
            "r=-1",
            "g=256",
            "b=0.5",
            "b=NULL",
        ] {
            let settings = settings();
            let db = cache();
            insert(&db, "video_frame_work", &selected()[0].path);
            db.execute(&format!("UPDATE video_frame_work SET {update}"), [])
                .unwrap();
            assert!(review(&settings, &db).is_err(), "{update}");
        }
    }
    #[test]
    fn duplicate_natural_keys_refuse_review_in_all_video_formats() {
        for table in ["video_index_state", "video_frames", "video_frame_work"] {
            let settings = settings();
            let db = cache();
            insert(&db, table, &selected()[0].path);
            db.execute(&format!("INSERT INTO {table} SELECT * FROM {table}"), [])
                .unwrap();
            assert!(review(&settings, &db)
                .unwrap_err()
                .contains("Duplicate saved video cache record"));
        }
        let settings = settings();
        let db = cache();
        insert(&db, "video_frames", &selected()[0].path);
        db.execute("UPDATE video_frames SET seconds=0", []).unwrap();
        db.execute("INSERT INTO video_frames SELECT root,path,modified,bytes,model,-0.0,vector FROM video_frames", []).unwrap();
        assert!(review(&settings, &db).unwrap_err().contains("Duplicate"));
    }
    #[test]
    fn video_rows_share_record_candidate_and_byte_budgets_with_other_formats() {
        let settings = settings();
        let db = cache();
        for i in 0..1000 {
            insert(
                &db,
                "video_index_state",
                &format!("{ROOT}/unrelated-{i}.mp4"),
            );
        }
        db.execute_batch("CREATE TABLE semantic_embeddings(root TEXT,path TEXT,modified_unix INTEGER,model_sha256 TEXT,dimensions INTEGER,vector BLOB)").unwrap();
        db.execute(
            "INSERT INTO semantic_embeddings VALUES(?1,?2,1,'fixture',512,zeroblob(2048))",
            params![ROOT, selected()[0].path],
        )
        .unwrap();
        assert!(review(&settings, &db)
            .unwrap_err()
            .contains("1000 saved records"));
        let db = cache();
        // Every saved frame adds a candidate; there is no per-format budget bypass.
        for i in 0..257 {
            db.execute(
                "INSERT INTO video_frames VALUES(?1,?2,1,100,'fixture',?3,zeroblob(2048))",
                params![ROOT, selected()[0].path, f64::from(i) / 10.0],
            )
            .unwrap();
        }
        assert!(review(&settings, &db)
            .unwrap_err()
            .contains("256 candidates"));
        let db = cache();
        let root = format!("C:/{}", "r".repeat(3990));
        // Valid individually bounded rows whose aggregate encoded metadata exceeds 8 MiB.
        for i in 0..1000 {
            db.execute(
                "INSERT INTO video_index_state VALUES(?1,?2,1,100,?3)",
                params![root, format!("{root}/{i}.mp4"), "m".repeat(1024)],
            )
            .unwrap();
        }
        assert!(review(&settings, &db).unwrap_err().contains("budget"));
    }
    #[test]
    fn cancellation_checks_cover_rows_payloads_and_candidates() {
        use std::cell::Cell;
        let settings = settings();
        let db = cache();
        for format in [Format::Index, Format::Frame, Format::Work] {
            insert(&db, format.table(), &selected()[0].path);
        }
        let count = Cell::new(0);
        let run = |check: &dyn Fn() -> Result<(), String>| {
            scan_with_stores(
                &settings,
                Stores {
                    image_cache: Some(&db),
                    ..Stores::default()
                },
                &selected(),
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
                        Err("video fixture cancelled".into())
                    } else {
                        Ok(())
                    }
                })
                .unwrap_err(),
                "video fixture cancelled"
            );
        }
    }
}
