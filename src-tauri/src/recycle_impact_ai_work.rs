//! Saved queue/policy metadata only. Never initialize AI stores or run inference.
use super::*;
const MAX_AI_ROW: usize = 16 * 1024;
impl Scan<'_> {
    pub(super) fn ai_work_references(&mut self, db: &Connection) -> Result<(), String> {
        self.note("Saved AI jobs and exclusions are workspace-owned path/policy candidates, not current content identity, available results, live-worker state or media ownership");
        self.note("No models or recorded source paths are opened by the saved AI metadata scan");
        self.note(
            "Saved indexing pauses name a workspace, never a file; they are not read or compared",
        );
        if self.table_present(db, "jobs")? {
            self.ai_jobs(db)?;
        }
        if self.table_present(db, "exclusions")? {
            self.ai_exclusions(db)?;
        }
        Ok(())
    }
    fn ai_jobs(&mut self, db: &Connection) -> Result<(), String> {
        let has_version:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('jobs') WHERE name='source_version')",[],|r|r.get(0)).map_err(|_|"AI job schema is unavailable")?;
        self.record(b"AI job source_version")?;
        self.record(if has_version { b"present" } else { b"absent" })?;
        let mut size="length(CAST(workspace AS BLOB))+length(CAST(root AS BLOB))+length(CAST(path AS BLOB))+length(CAST(modified AS BLOB))+length(CAST(bytes AS BLOB))+length(CAST(service AS BLOB))+length(CAST(model AS BLOB))+length(CAST(status AS BLOB))+coalesce(length(CAST(error AS BLOB)),0)+coalesce(length(CAST(attempted AS BLOB)),0)".to_string();
        if has_version {
            size.push_str("+coalesce(length(CAST(source_version AS BLOB)),0)");
        }
        let columns = [
            "workspace",
            "root",
            "path",
            "modified",
            "bytes",
            "service",
            "model",
            "status",
            "error",
            "attempted",
        ];
        let fields = columns
            .iter()
            .map(|column| format!("CASE WHEN {size}<=?1 THEN {column} END"))
            .collect::<Vec<_>>()
            .join(",");
        let version = if has_version {
            format!("CASE WHEN {size}<=?1 THEN source_version END")
        } else {
            "NULL".into()
        };
        let mut statement = db
            .prepare(&format!(
                "SELECT {size},{fields},{version} FROM jobs ORDER BY workspace,root,path,service"
            ))
            .map_err(|_| "AI job schema is unsupported")?;
        let mut rows = statement
            .query([MAX_AI_ROW])
            .map_err(|_| "AI job snapshot is unavailable")?;
        let mut previous = None;
        while let Some(row) = rows.next().map_err(|_| "AI job row is unavailable")? {
            let size: usize = row.get(0).map_err(|_| "Invalid AI job size")?;
            self.library_row(size, MAX_AI_ROW, "AI jobs exceed the review byte budget")?;
            let workspace: String = row.get(1).map_err(|_| "Invalid AI job owner")?;
            let root: String = row.get(2).map_err(|_| "Invalid AI job root")?;
            let path: String = row.get(3).map_err(|_| "Invalid AI job path")?;
            let modified: i64 = row.get(4).map_err(|_| "Invalid AI job timestamp")?;
            let bytes: i64 = row.get(5).map_err(|_| "Invalid AI job length")?;
            let service: String = row.get(6).map_err(|_| "Invalid AI job service")?;
            let model: String = row.get(7).map_err(|_| "Invalid AI job model")?;
            let status: String = row.get(8).map_err(|_| "Invalid AI job state")?;
            let error: Option<String> = row.get(9).map_err(|_| "Invalid AI job diagnostic")?;
            let attempted: Option<i64> = row.get(10).map_err(|_| "Invalid AI attempt time")?;
            let version: Option<String> = row.get(11).map_err(|_| "Invalid AI source version")?;
            label(&workspace, 120)?;
            label(&model, 1024)?;
            let root_key = key(&root)?;
            let path_key = key(&path)?;
            let service_name = match service.as_str() {
                "semantic" => "Image search",
                "ocr" => "Text recognition",
                "people" => "People indexing",
                "video" => "Video search",
                _ => return Err("Unsupported saved AI service".into()),
            };
            let state_name = match status.as_str() {
                "pending" => "queued",
                "running" => "in progress",
                "indexed" => "marked indexed",
                "failed" => "failed",
                "blocked" => "blocked",
                "skipped" => "skipped",
                _ => return Err("Unsupported saved AI job state".into()),
            };
            if !within(&path_key, &root_key)
                || modified < 0
                || bytes < 0
                || attempted.is_some_and(|at| at < 0)
                || error.as_ref().is_some_and(|e| e.len() > 4096)
                || repeated(
                    &mut previous,
                    (
                        workspace.clone(),
                        root.clone(),
                        path.clone(),
                        service.clone(),
                    ),
                )
            {
                return Err(
                    "AI job metadata is invalid, duplicated or outside its saved folder".into(),
                );
            }
            if let Some(version) = version.as_ref().filter(|v| !v.is_empty()) {
                label(version, 256)?;
            } else {
                self.note("Some saved AI jobs lack a source version; source-content relationships are not verified");
            }
            self.stream(
                &serde_json::to_vec(&(
                    &workspace, &root, &path, modified, bytes, &service, &model, &status, &error,
                    attempted, &version,
                ))
                .map_err(|e| e.to_string())?,
            )?;
            let id = format!(
                "{:x}",
                Sha256::digest(
                    serde_json::to_vec(&(&workspace, &root, &path, &service))
                        .map_err(|e| e.to_string())?
                )
            );
            for index in 0..self.keys.len() {
                (self.check)()?;
                if self.keys[index].is(&path_key) {
                    self.add(
                        index,
                        Reference {
                            kind: "ai_job",
                            workspace_id: Some(workspace.clone()),
                            workspace_name: self
                                .names
                                .get(&workspace)
                                .filter(|n| !n.is_empty())
                                .cloned(),
                            name: format!("{service_name} work — {state_name}"),
                            id: id.clone(),
                            revision: None,
                            history_id: None,
                            source_snapshot: None,
                        },
                    )?;
                }
            }
        }
        Ok(())
    }
    fn ai_exclusions(&mut self, db: &Connection) -> Result<(), String> {
        let size = "length(CAST(workspace AS BLOB))+length(CAST(folder AS BLOB))";
        let mut statement=db.prepare(&format!("SELECT {size},CASE WHEN {size}<=?1 THEN workspace END,CASE WHEN {size}<=?1 THEN folder END FROM exclusions ORDER BY workspace,folder LIMIT 1001")).map_err(|_|"AI exclusion schema is unsupported")?;
        let mut rows = statement
            .query([MAX_AI_ROW])
            .map_err(|_| "AI exclusion snapshot is unavailable")?;
        let mut seen = HashSet::new();
        while let Some(row) = rows.next().map_err(|_| "AI exclusion row is unavailable")? {
            self.entry()?;
            let size: usize = row.get(0).map_err(|_| "Invalid AI exclusion size")?;
            if size > MAX_AI_ROW || size > self.remaining {
                return Err("AI exclusions exceed the review byte budget".into());
            }
            let workspace: String = row.get(1).map_err(|_| "Invalid AI exclusion owner")?;
            let folder: String = row.get(2).map_err(|_| "Invalid AI exclusion folder")?;
            label(&workspace, 120)?;
            let folder_key = key(&folder)?;
            if !seen.insert((workspace.clone(), folder.clone())) {
                return Err("Duplicate saved AI exclusion".into());
            }
            self.record(&serde_json::to_vec(&(&workspace, &folder)).map_err(|e| e.to_string())?)?;
            for index in 0..self.keys.len() {
                (self.check)()?;
                if self.keys[index].inside(&folder_key) {
                    self.add(
                        index,
                        Reference {
                            kind: "ai_exclusion",
                            workspace_id: Some(workspace.clone()),
                            workspace_name: self
                                .names
                                .get(&workspace)
                                .filter(|n| !n.is_empty())
                                .cloned(),
                            name: "Folder excluded from local AI".into(),
                            id: folder.clone(),
                            revision: None,
                            history_id: None,
                            source_snapshot: None,
                        },
                    )?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{selection, settings, ROOT};
    use super::*;
    use rusqlite::params;
    fn work(version: bool) -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE jobs(workspace TEXT,root TEXT,path TEXT,modified INTEGER,bytes INTEGER,service TEXT,model TEXT,status TEXT,error TEXT,attempted INTEGER);CREATE TABLE exclusions(workspace TEXT,folder TEXT);").unwrap();
        if version {
            db.execute_batch("ALTER TABLE jobs ADD COLUMN source_version TEXT DEFAULT ''")
                .unwrap();
        }
        db
    }
    fn job(db: &Connection, workspace: &str, path: &str, service: &str, status: &str) {
        db.execute("INSERT INTO jobs(workspace,root,path,modified,bytes,service,model,status,error,attempted) VALUES(?1,?2,?3,10,7,?4,'fixture-model',?5,NULL,NULL)",params![workspace,ROOT,path,service,status]).unwrap();
    }
    fn review(
        settings: &Connection,
        work: Option<&Connection>,
    ) -> Result<(Impact, String), String> {
        scan_with_ai_work(settings, None, work, &selection(), &[None], &|| Ok(()))
    }
    #[test]
    fn all_supported_services_and_states_are_saved_path_candidates_only() {
        let settings = settings();
        let db = work(true);
        for state in [
            "pending", "running", "indexed", "failed", "blocked", "skipped",
        ] {
            for service in ["semantic", "ocr", "people", "video"] {
                job(
                    &db,
                    &format!("removed-{state}"),
                    &selection()[0].path,
                    service,
                    state,
                );
            }
        }
        let changes = (settings.total_changes(), db.total_changes());
        let report = review(&settings, Some(&db)).unwrap().0;
        let refs = report.items[0]
            .references
            .iter()
            .filter(|r| r.kind == "ai_job")
            .collect::<Vec<_>>();
        assert_eq!(refs.len(), 24);
        assert!(refs
            .iter()
            .all(|r| r.workspace_id.as_ref().unwrap().starts_with("removed-")
                && r.workspace_name.is_none()
                && r.id.len() == 64
                && r.revision.is_none()
                && r.history_id.is_none()
                && r.source_snapshot.is_none()));
        assert!(!report.complete);
        assert_eq!(changes, (settings.total_changes(), db.total_changes()));
    }
    #[test]
    fn exclusions_are_folder_policy_candidates_with_saved_owners() {
        let settings = settings();
        let db = work(true);
        for folder in [ROOT, "C:/Media-old", "C:/Media/nested"] {
            db.execute("INSERT INTO exclusions VALUES('one',?1)", [folder])
                .unwrap();
        }
        let report = review(&settings, Some(&db)).unwrap().0;
        let refs = report.items[0]
            .references
            .iter()
            .filter(|r| r.kind == "ai_exclusion")
            .collect::<Vec<_>>();
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].id, ROOT);
        assert_eq!(refs[0].workspace_name.as_deref(), Some("Library"));
    }
    #[test]
    fn all_job_fields_and_removal_change_freshness_even_without_path_matches() {
        for sql in [
            "UPDATE jobs SET workspace='other'",
            "UPDATE jobs SET root='C:/'",
            "UPDATE jobs SET path='C:/Media/elsewhere.jpg'",
            "UPDATE jobs SET modified=11",
            "UPDATE jobs SET bytes=8",
            "UPDATE jobs SET service='ocr'",
            "UPDATE jobs SET model='changed-model'",
            "UPDATE jobs SET status='indexed'",
            "UPDATE jobs SET error='private diagnostic'",
            "UPDATE jobs SET attempted=99",
            "UPDATE jobs SET source_version='opaque-older-version'",
            "DELETE FROM jobs",
        ] {
            let settings = settings();
            let db = work(true);
            job(&db, "one", "C:/Media/unselected.jpg", "semantic", "pending");
            let before = review(&settings, Some(&db)).unwrap().1;
            db.execute_batch(sql).unwrap();
            assert_ne!(before, review(&settings, Some(&db)).unwrap().1, "{sql}");
        }
    }
    #[test]
    fn exclusion_owner_path_and_removal_change_freshness() {
        let settings = settings();
        let db = work(true);
        db.execute_batch("INSERT INTO exclusions VALUES('one','C:/Other')")
            .unwrap();
        let a = review(&settings, Some(&db)).unwrap().1;
        db.execute_batch("UPDATE exclusions SET workspace='removed'")
            .unwrap();
        let b = review(&settings, Some(&db)).unwrap().1;
        assert_ne!(a, b);
        db.execute_batch("UPDATE exclusions SET folder='C:/Elsewhere'")
            .unwrap();
        let c = review(&settings, Some(&db)).unwrap().1;
        assert_ne!(b, c);
        db.execute_batch("DELETE FROM exclusions").unwrap();
        assert_ne!(c, review(&settings, Some(&db)).unwrap().1);
    }
    #[test]
    fn unavailable_empty_missing_and_legacy_schemas_are_explicit_and_unmodified() {
        let settings = settings();
        let (_, unavailable) = review(&settings, None).unwrap();
        let empty = Connection::open_in_memory().unwrap();
        let (report, missing) = review(&settings, Some(&empty)).unwrap();
        assert_ne!(unavailable, missing);
        assert!(report
            .limitations
            .iter()
            .any(|s| s.contains("jobs is unavailable")));
        assert_eq!(empty.total_changes(), 0);
        let legacy = work(false);
        job(&legacy, "one", &selection()[0].path, "semantic", "indexed");
        let changes = legacy.total_changes();
        let (report, a) = review(&settings, Some(&legacy)).unwrap();
        assert!(report
            .limitations
            .iter()
            .any(|s| s.contains("lack a source version")));
        assert_eq!(legacy.total_changes(), changes);
        assert_eq!(
            legacy
                .query_row(
                    "SELECT count(*) FROM pragma_table_info('jobs') WHERE name='source_version'",
                    [],
                    |r| r.get::<_, i64>(0)
                )
                .unwrap(),
            0
        );
        legacy
            .execute_batch("ALTER TABLE jobs ADD COLUMN source_version TEXT DEFAULT ''")
            .unwrap();
        assert_ne!(a, review(&settings, Some(&legacy)).unwrap().1);
    }
    #[test]
    fn malformed_duplicate_future_and_partial_metadata_refuses_success() {
        for sql in [
            "UPDATE jobs SET workspace=''",
            "UPDATE jobs SET root='relative'",
            "UPDATE jobs SET path='C:/Outside/a.jpg'",
            "UPDATE jobs SET bytes=-1",
            "UPDATE jobs SET modified=-1",
            "UPDATE jobs SET service='future'",
            "UPDATE jobs SET status='future'",
            "UPDATE jobs SET model=char(10)",
            "UPDATE jobs SET attempted=-1",
            "UPDATE jobs SET source_version=zeroblob(10)",
            "INSERT INTO jobs SELECT * FROM jobs",
        ] {
            let settings = settings();
            let db = work(true);
            job(&db, "one", &selection()[0].path, "semantic", "pending");
            db.execute_batch(sql).unwrap();
            let changes = db.total_changes();
            assert!(review(&settings, Some(&db)).is_err(), "{sql}");
            assert_eq!(changes, db.total_changes());
        }
        let settings = settings();
        let db = work(true);
        db.execute_batch("INSERT INTO exclusions VALUES('one','C:/Media'),('one','C:/Media')")
            .unwrap();
        assert!(review(&settings, Some(&db)).is_err());
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE jobs(workspace TEXT)")
            .unwrap();
        assert!(review(&settings, Some(&db)).is_err());
    }
    #[test]
    fn jobs_for_other_files_do_not_use_up_the_review_limits() {
        let settings = settings();
        let db = work(true);
        job(&db, "one", &selection()[0].path, "semantic", "pending");
        db.execute_batch("UPDATE jobs SET error=zeroblob(1000000)")
            .unwrap();
        assert!(review(&settings, Some(&db))
            .unwrap_err()
            .contains("byte budget"));
        let db = work(true);
        for id in 0..1001 {
            job(
                &db,
                &format!("w{id}"),
                "C:/Media/unselected.jpg",
                "semantic",
                "pending",
            );
        }
        let (impact, stamp) = review(&settings, Some(&db)).unwrap();
        assert!(impact.items[0]
            .references
            .iter()
            .all(|r| r.kind != "ai_job"));
        // Rows past the old limit are still fingerprinted and validated.
        db.execute("UPDATE jobs SET status='failed' WHERE workspace='w999'", [])
            .unwrap();
        assert_ne!(stamp, review(&settings, Some(&db)).unwrap().1);
        db.execute("UPDATE jobs SET status='later' WHERE workspace='w999'", [])
            .unwrap();
        assert!(review(&settings, Some(&db)).is_err());
        let db = work(true);
        for id in 0..257 {
            job(
                &db,
                &format!("w{id}"),
                &selection()[0].path,
                "semantic",
                "pending",
            );
        }
        assert!(review(&settings, Some(&db)).unwrap_err().contains("256"));
        let db = work(true);
        for id in 0..1000 {
            job(
                &db,
                &format!("w{id}"),
                "C:/Media/unselected.jpg",
                "semantic",
                "pending",
            );
        }
        db.execute(
            "UPDATE jobs SET error=?1,model=?2",
            params!["\\".repeat(4000), "m".repeat(1000)],
        )
        .unwrap();
        // More than 8 MiB of unrelated diagnostics is read without being kept.
        assert!(review(&settings, Some(&db)).is_ok());
    }
    #[test]
    fn private_diagnostics_are_fingerprinted_without_being_returned() {
        let settings = settings();
        let db = work(true);
        job(&db, "one", &selection()[0].path, "ocr", "failed");
        db.execute("UPDATE jobs SET error='PRIVATE-DIAGNOSTIC-CONTENT'", [])
            .unwrap();
        let (report, first) = review(&settings, Some(&db)).unwrap();
        assert!(!serde_json::to_string(&report)
            .unwrap()
            .contains("PRIVATE-DIAGNOSTIC-CONTENT"));
        db.execute("UPDATE jobs SET error='CHANGED-DIAGNOSTIC-CONTENT'", [])
            .unwrap();
        assert_ne!(first, review(&settings, Some(&db)).unwrap().1);
    }
    #[test]
    fn preferences_are_bounded_fingerprinted_and_never_authorize_access() {
        let settings = settings();
        let db = work(true);
        let old = review(&settings, Some(&db)).unwrap().1;
        settings
            .execute(
                "INSERT INTO user_data VALUES('openphoto.ai.optin','false')",
                [],
            )
            .unwrap();
        let a = review(&settings, Some(&db)).unwrap().1;
        assert_ne!(old, a);
        settings
            .execute(
                "UPDATE user_data SET value='true' WHERE key='openphoto.ai.optin'",
                [],
            )
            .unwrap();
        let b = review(&settings, Some(&db)).unwrap().1;
        assert_ne!(a, b);
        settings
            .execute(
                "INSERT INTO user_data VALUES('openphoto.ai.device','cpu')",
                [],
            )
            .unwrap();
        assert_ne!(b, review(&settings, Some(&db)).unwrap().1);
        settings
            .execute(
                "UPDATE user_data SET value='future-shape' WHERE key='openphoto.ai.optin'",
                [],
            )
            .unwrap();
        assert!(review(&settings, Some(&db)).is_err());
    }
    #[test]
    fn cancellation_releases_snapshot_without_writes_or_reconciliation() {
        use std::cell::Cell;
        let settings = settings();
        let db = work(true);
        for id in 0..40 {
            job(
                &db,
                &format!("w{id}"),
                "C:/Media/unselected.jpg",
                "semantic",
                "pending",
            );
        }
        let calls = Cell::new(0);
        let (_, stamp) =
            scan_with_ai_work(&settings, None, Some(&db), &selection(), &[None], &|| {
                calls.set(calls.get() + 1);
                Ok(())
            })
            .unwrap();
        let stop = calls.get() - 10;
        calls.set(0);
        let before = db.total_changes();
        assert_eq!(
            scan_with_ai_work(&settings, None, Some(&db), &selection(), &[None], &|| {
                calls.set(calls.get() + 1);
                if calls.get() >= stop {
                    Err("fixture cancelled".into())
                } else {
                    Ok(())
                }
            })
            .unwrap_err(),
            "fixture cancelled"
        );
        assert_eq!(db.total_changes(), before);
        assert_eq!(stamp, review(&settings, Some(&db)).unwrap().1);
    }
    /// Prints the time of one complete scan. Everything stays in memory.
    #[test]
    #[ignore = "explicit large-library timing: 1,000,000 jobs and 100,000 embeddings in memory"]
    fn large_library_scan_timing() {
        let settings = settings();
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(r"CREATE TABLE jobs(workspace TEXT,root TEXT,path TEXT,modified INTEGER,bytes INTEGER,service TEXT,model TEXT,status TEXT NOT NULL DEFAULT 'pending',error TEXT,attempted INTEGER,source_version TEXT,PRIMARY KEY(workspace,root,path,service));
            WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM n WHERE i<249999), s(v) AS (VALUES('semantic'),('ocr'),('people'),('video'))
            INSERT INTO jobs SELECT 'one','C:\Media',printf('C:\Media\%04d\photo-%06d.jpg',i/500,i),10,1000,v,'model','indexed',NULL,20,'source-v1:1000:10:0:'||printf('%064d',i) FROM n,s;").unwrap();
        let cache = Connection::open_in_memory().unwrap();
        cache.execute_batch(r"CREATE TABLE semantic_embeddings(root TEXT,path TEXT,modified_unix INTEGER,model_sha256 TEXT,dimensions INTEGER,vector BLOB,PRIMARY KEY(root,path));
            WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM n WHERE i<99999)
            INSERT INTO semantic_embeddings SELECT 'C:\Media',printf('C:\Media\photo-%06d.jpg',i),10,'model',512,zeroblob(2048) FROM n;").unwrap();
        let started = std::time::Instant::now();
        let (impact, _) = scan_with_stores(
            &settings,
            Stores {
                ai_work: Some(&db),
                image_cache: Some(&cache),
                ..Stores::default()
            },
            &selection(),
            &[None],
            &|| Ok(()),
        )
        .unwrap();
        println!("1,100,000 saved rows scanned in {:?}", started.elapsed());
        assert!(impact.items[0]
            .references
            .iter()
            .all(|r| r.kind != "ai_job"));
    }
}
