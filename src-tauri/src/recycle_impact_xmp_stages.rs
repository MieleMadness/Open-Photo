//! Bounded historical creation metadata only. Never open a recorded file.
use super::*;
const MAX_STAGE_ROW: usize = 4096;

fn native_identity(value: &str) -> bool {
    let parts = value.split(':').collect::<Vec<_>>();
    if parts.len() != 3 || value.len() > 32 {
        return false;
    }
    let values = parts
        .iter()
        .map(|part| {
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                None
            } else {
                part.parse::<u32>().ok()
            }
        })
        .collect::<Option<Vec<_>>>();
    values.is_some_and(|values| values[0] != 0 && (values[1] != 0 || values[2] != 0))
}

impl Scan<'_> {
    pub(super) fn xmp_stage_references(&mut self, db: &Connection) -> Result<(), String> {
        if !self.table_present(db, "xmp_stage_creations")? {
            return Ok(());
        }
        self.note("XMP temporary-file creation records are historical observations; file existence, staged contents, present ownership and historical intent consistency are not verified");
        self.note("XMP temporary-file candidates use matching saved journal owner/path metadata; historical IDs can be reused and these records never authorize recovery or cleanup");
        let history_columns = ["intent_state", "intent_backup_name", "intent_decision_hash"];
        let mut present = Vec::new();
        for column in history_columns {
            let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('xmp_stage_creations') WHERE name=?1)",[column],|r|r.get(0)).map_err(|_|"Creation-intent schema is unavailable")?;
            self.record(column.as_bytes())?;
            self.record(if exists { b"present" } else { b"absent" })?;
            present.push(exists);
        }
        let columns = [
            "workspace",
            "operation",
            "name",
            "format_version",
            "creator_identity",
            "parent_identity",
            "candidate_hash",
            "candidate_bytes",
            "intent_hash",
        ];
        let mut size = columns
            .iter()
            .map(|column| format!("length(CAST({column} AS BLOB))"))
            .collect::<Vec<_>>()
            .join("+");
        for (column, exists) in history_columns.iter().zip(&present) {
            if *exists {
                size.push_str(&format!("+coalesce(length(CAST({column} AS BLOB)),0)"));
            }
        }
        let bounded = columns
            .iter()
            .map(|column| format!("CASE WHEN {size}<=?1 THEN {column} END"))
            .collect::<Vec<_>>()
            .join(",");
        let extras = history_columns
            .iter()
            .zip(&present)
            .map(|(column, exists)| {
                if *exists {
                    format!("CASE WHEN {size}<=?1 THEN {column} END")
                } else {
                    "NULL".into()
                }
            })
            .collect::<Vec<_>>()
            .join(",");
        let sql = format!("SELECT {size},{bounded},{extras} FROM xmp_stage_creations ORDER BY workspace,operation,name LIMIT 1001");
        let mut statement = db
            .prepare(&sql)
            .map_err(|_| "XMP creation-record schema is unsupported")?;
        let mut rows = statement
            .query([MAX_STAGE_ROW])
            .map_err(|_| "XMP creation-record snapshot is unavailable")?;
        let mut seen = HashSet::new();
        while let Some(row) = rows
            .next()
            .map_err(|_| "XMP creation-record row is unavailable")?
        {
            self.entry()?;
            let size: usize = row.get(0).map_err(|_| "Invalid XMP creation-record size")?;
            if size > MAX_STAGE_ROW || size > self.remaining {
                return Err("XMP creation records exceed the review byte budget".into());
            }
            let workspace: String = row.get(1).map_err(|_| "Invalid XMP creation workspace")?;
            let operation: i64 = row.get(2).map_err(|_| "Invalid XMP creation operation")?;
            let name: String = row.get(3).map_err(|_| "Invalid XMP creation name")?;
            let version: i64 = row.get(4).map_err(|_| "Invalid XMP creation version")?;
            let creator: String = row.get(5).map_err(|_| "Invalid XMP creator identity")?;
            let parent: String = row
                .get(6)
                .map_err(|_| "Invalid XMP creation parent identity")?;
            let candidate: String = row
                .get(7)
                .map_err(|_| "Invalid XMP creation candidate hash")?;
            let bytes: i64 = row
                .get(8)
                .map_err(|_| "Invalid XMP intended candidate length")?;
            let intent: String = row.get(9).map_err(|_| "Invalid XMP creation intent hash")?;
            label(&workspace, 120)?;
            let digest =
                |value: &str| value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit());
            if operation <= 0
                || operation > 9_007_199_254_740_991
                || name.len() > 128
                || !crate::xmp_staging_inventory::matches_operation(&name, operation)
                || !native_identity(&creator)
                || !native_identity(&parent)
                || !digest(&candidate)
                || !digest(&intent)
                || bytes < 0
                || bytes as u64 > crate::MAX_XMP_SIDECAR_BYTES
                || !seen.insert((workspace.clone(), operation, name.clone()))
            {
                return Err("XMP creation record is malformed, duplicated or unsupported".into());
            }
            let history = crate::xmp_creation_intent::parse(
                version,
                operation,
                &name,
                row.get(10).map_err(|_| "Invalid recorded creation state")?,
                row.get(11)
                    .map_err(|_| "Invalid recorded creation backup")?,
                row.get(12)
                    .map_err(|_| "Invalid recorded creation decision")?,
            )?;
            if history.is_none() {
                self.note("Some creation records predate saved intent fields; their historical intent consistency cannot be checked");
            }
            self.record(
                &serde_json::to_vec(&(
                    &workspace, operation, &name, version, &creator, &parent, &candidate, bytes,
                    &intent, &history,
                ))
                .map_err(|e| e.to_string())?,
            )?;
            let selected = match self.xmp_paths.get(&operation) {
                Some(path) if path.workspace == workspace => path.selected.clone(),
                _ => {
                    self.note("Some XMP temporary-file creation records have no matching journal owner/path; their relationships remain unresolved");
                    continue;
                }
            };
            for index in selected {
                self.add(
                    index,
                    Reference {
                        kind: "xmp_stage_creation",
                        workspace_id: Some(workspace.clone()),
                        workspace_name: self
                            .names
                            .get(&workspace)
                            .filter(|name| !name.is_empty())
                            .cloned(),
                        name: name.clone(),
                        id: operation.to_string(),
                        revision: None,
                        history_id: None,
                        source_snapshot: None,
                    },
                )?;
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
    fn fixture() -> Connection {
        let db = settings();
        db.execute_batch("CREATE TABLE xmp_stage_creations(workspace TEXT,operation INTEGER,name TEXT,format_version INTEGER,creator_identity TEXT,parent_identity TEXT,candidate_hash TEXT,candidate_bytes INTEGER,intent_hash TEXT);
            CREATE TABLE xmp_operations(id INTEGER PRIMARY KEY,workspace TEXT,root TEXT,path TEXT,state TEXT,candidate_hash TEXT,original TEXT,candidate TEXT,original_hash TEXT);").unwrap();
        db
    }
    fn operation(db: &Connection, id: i64, workspace: &str, path: &str, state: &str) {
        db.execute(
            "INSERT INTO xmp_operations VALUES(?1,?2,?3,?4,?5,?6,NULL,'<xmp/>',NULL)",
            params![
                id,
                workspace,
                ROOT,
                path,
                state,
                format!("{:x}", Sha256::digest(b"<xmp/>"))
            ],
        )
        .unwrap();
    }
    fn creation(db: &Connection, workspace: &str, operation: i64, stamp: i64) {
        db.execute(
            "INSERT INTO xmp_stage_creations VALUES(?1,?2,?3,1,'1:2:3','1:2:4',?4,6,?5)",
            params![
                workspace,
                operation,
                format!(".openphoto-xmp-123-{operation}-{stamp}.tmp"),
                "a".repeat(64),
                "b".repeat(64)
            ],
        )
        .unwrap();
    }
    fn stamp(db: &Connection) -> String {
        scan(db, None, &selection(), &|| Ok(())).unwrap().1
    }
    #[test]
    fn all_journal_states_and_removed_owners_produce_path_candidates_only() {
        let db = fixture();
        for (index, state) in [
            "prepared",
            "review_required",
            "applying",
            "backed_up",
            "restoring",
            "published",
            "applied",
            "restored",
            "cancelled",
            "kept_external",
        ]
        .iter()
        .enumerate()
        {
            let id = index as i64 + 1;
            operation(&db, id, "removed", &selection()[0].path, state);
            creation(&db, "removed", id, 1);
        }
        let before = db.total_changes();
        let (report, first) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        let records = report.items[0]
            .references
            .iter()
            .filter(|r| r.kind == "xmp_stage_creation")
            .collect::<Vec<_>>();
        assert_eq!(records.len(), 10);
        assert!(records
            .iter()
            .all(|r| r.workspace_id.as_deref() == Some("removed")
                && r.workspace_name.is_none()
                && r.name.ends_with(".tmp")
                && r.revision.is_none()
                && r.history_id.is_none()
                && r.source_snapshot.is_none()));
        assert!(!report.complete);
        assert!(report
            .limitations
            .iter()
            .any(|note| note.contains("present ownership")));
        assert_eq!(first, stamp(&db));
        assert_eq!(before, db.total_changes());
    }
    #[test]
    fn multiple_attempts_and_shared_selected_paths_retain_separate_candidates() {
        let db = fixture();
        operation(&db, 7, "one", &selection()[0].path, "applied");
        creation(&db, "one", 7, 1);
        creation(&db, "one", 7, 2);
        let mut selected = selection();
        selected.push(
            serde_json::from_value(serde_json::json!({
                "root":ROOT,"path":format!("{ROOT}\\other.jpg"),"expected_source_version":"saved"
            }))
            .unwrap(),
        );
        let report = scan(&db, None, &selected, &|| Ok(())).unwrap().0;
        let records = report.items[0]
            .references
            .iter()
            .filter(|r| r.kind == "xmp_stage_creation")
            .collect::<Vec<_>>();
        assert_eq!(records.len(), 2);
        assert!(records
            .iter()
            .all(|r| r.workspace_name.as_deref() == Some("Library")));
        assert!(report.items[1]
            .references
            .iter()
            .all(|r| r.kind != "xmp_stage_creation"));
    }
    #[test]
    fn orphan_and_mismatched_owner_records_are_fingerprinted_without_fabricated_paths() {
        let db = fixture();
        operation(&db, 7, "one", &selection()[0].path, "published");
        creation(&db, "removed", 7, 1);
        creation(&db, "removed", 8, 1);
        let (report, a) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        assert!(report.items[0]
            .references
            .iter()
            .all(|r| r.kind != "xmp_stage_creation"));
        assert!(report
            .limitations
            .iter()
            .any(|note| note.contains("relationships remain unresolved")));
        db.execute(
            "UPDATE xmp_stage_creations SET parent_identity='1:2:5' WHERE operation=8",
            [],
        )
        .unwrap();
        assert_ne!(a, stamp(&db));
        db.execute_batch("DROP TABLE xmp_operations").unwrap();
        let report = scan(&db, None, &selection(), &|| Ok(())).unwrap().0;
        assert!(report
            .limitations
            .iter()
            .any(|note| note.contains("relationships remain unresolved")));
    }
    #[test]
    fn every_creation_field_and_removal_changes_the_fresh_stamp() {
        for sql in [
            "UPDATE xmp_stage_creations SET workspace='other'",
            "UPDATE xmp_stage_creations SET operation=8,name='.openphoto-xmp-123-8-1.tmp'",
            "UPDATE xmp_stage_creations SET name='.openphoto-xmp-123-7-2.tmp'",
            "UPDATE xmp_stage_creations SET creator_identity='1:2:5'",
            "UPDATE xmp_stage_creations SET parent_identity='1:2:5'",
            "UPDATE xmp_stage_creations SET candidate_hash=replace(candidate_hash,'a','c')",
            "UPDATE xmp_stage_creations SET candidate_bytes=7",
            "UPDATE xmp_stage_creations SET intent_hash=replace(intent_hash,'b','c')",
            "DELETE FROM xmp_stage_creations",
        ] {
            let db = fixture();
            creation(&db, "removed", 7, 1);
            let before = stamp(&db);
            db.execute_batch(sql).unwrap();
            assert_ne!(before, stamp(&db), "{sql}");
        }
    }
    #[test]
    fn missing_empty_and_removed_tables_remain_distinct_and_read_only() {
        let db = settings();
        let absent = stamp(&db);
        db.execute_batch("CREATE TABLE xmp_stage_creations(workspace TEXT,operation INTEGER,name TEXT,format_version INTEGER,creator_identity TEXT,parent_identity TEXT,candidate_hash TEXT,candidate_bytes INTEGER,intent_hash TEXT)").unwrap();
        assert_ne!(absent, stamp(&db));
        db.execute_batch("DROP TABLE xmp_stage_creations").unwrap();
        let before = db.total_changes();
        let report = scan(&db, None, &selection(), &|| Ok(())).unwrap().0;
        assert_eq!(absent, stamp(&db));
        assert!(report
            .limitations
            .iter()
            .any(|note| note.contains("xmp_stage_creations")));
        assert_eq!(before, db.total_changes());
    }
    #[test]
    fn malformed_or_future_creation_records_fail_without_writes() {
        for sql in [
            "UPDATE xmp_stage_creations SET workspace=''",
            "UPDATE xmp_stage_creations SET workspace=char(10)",
            "UPDATE xmp_stage_creations SET operation=0",
            "UPDATE xmp_stage_creations SET operation=9007199254740992",
            "UPDATE xmp_stage_creations SET operation=1.5",
            "UPDATE xmp_stage_creations SET name='../foreign.tmp'",
            "UPDATE xmp_stage_creations SET name='.openphoto-xmp-0-7-1.tmp'",
            "UPDATE xmp_stage_creations SET name='.openphoto-xmp-123-8-1.tmp'",
            "UPDATE xmp_stage_creations SET name='.openphoto-xmp-123-7-340282366920938463463374607431768211456.tmp'",
            "UPDATE xmp_stage_creations SET format_version=2",
            "UPDATE xmp_stage_creations SET creator_identity='0:2:3'",
            "UPDATE xmp_stage_creations SET parent_identity='1:0:0'",
            "UPDATE xmp_stage_creations SET parent_identity='1:2:4294967296'",
            "UPDATE xmp_stage_creations SET creator_identity='1:2:-1'",
            "UPDATE xmp_stage_creations SET candidate_hash='invalid'",
            "UPDATE xmp_stage_creations SET candidate_bytes=-1",
            "UPDATE xmp_stage_creations SET candidate_bytes=99999999",
            "UPDATE xmp_stage_creations SET intent_hash=NULL",
            "UPDATE xmp_stage_creations SET name=zeroblob(10)",
        ] {
            let db=fixture();
            creation(&db,"removed",7,1);
            db.execute_batch(sql).unwrap();
            let changes=db.total_changes();
            assert!(scan(&db,None,&selection(),&||Ok(())).is_err(),"{sql}");
            assert_eq!(changes,db.total_changes());
        }
    }
    #[test]
    fn duplicate_and_partial_schemas_fail_closed() {
        let db = fixture();
        creation(&db, "removed", 7, 1);
        creation(&db, "removed", 7, 1);
        assert!(scan(&db, None, &selection(), &|| Ok(())).is_err());
        let db = settings();
        db.execute_batch("CREATE TABLE xmp_stage_creations(workspace TEXT)")
            .unwrap();
        assert!(scan(&db, None, &selection(), &|| Ok(())).is_err());
    }
    #[test]
    fn oversized_rows_are_refused_before_loading_their_payloads() {
        let db = fixture();
        creation(&db, "removed", 7, 1);
        db.execute(
            "UPDATE xmp_stage_creations SET workspace=zeroblob(2000000)",
            [],
        )
        .unwrap();
        let before = db.total_changes();
        assert!(scan(&db, None, &selection(), &|| Ok(()))
            .unwrap_err()
            .contains("byte budget"));
        assert_eq!(before, db.total_changes());
    }
    #[test]
    fn shared_record_and_candidate_budgets_include_creation_attempts() {
        let db = fixture();
        for id in 1..=1001 {
            creation(&db, "removed", id, 1);
        }
        assert!(scan(&db, None, &selection(), &|| Ok(()))
            .unwrap_err()
            .contains("1000"));
        let db = fixture();
        operation(&db, 7, "one", &selection()[0].path, "applied");
        for stamp in 1..=256 {
            creation(&db, "one", 7, stamp);
        }
        assert!(scan(&db, None, &selection(), &|| Ok(()))
            .unwrap_err()
            .contains("256"));
        let db = fixture();
        for id in 1..=1000 {
            operation(
                &db,
                id,
                "removed",
                &format!("{ROOT}\\unrelated-{id}.jpg"),
                "applied",
            );
        }
        creation(&db, "removed", 1, 1);
        assert!(scan(&db, None, &selection(), &|| Ok(()))
            .unwrap_err()
            .contains("1000"));
    }
    #[test]
    fn cancellation_during_metadata_scan_preserves_records_and_later_results() {
        use std::cell::Cell;
        let db = fixture();
        for id in 1..=50 {
            creation(&db, "removed", id, 1);
        }
        let calls = Cell::new(0);
        let (_, before) = scan(&db, None, &selection(), &|| {
            calls.set(calls.get() + 1);
            Ok(())
        })
        .unwrap();
        let stop = calls.get() - 10;
        calls.set(0);
        let changes = db.total_changes();
        let error = scan(&db, None, &selection(), &|| {
            calls.set(calls.get() + 1);
            if calls.get() >= stop {
                Err("fixture cancelled".into())
            } else {
                Ok(())
            }
        })
        .unwrap_err();
        assert_eq!(error, "fixture cancelled");
        assert_eq!(before, stamp(&db));
        assert_eq!(changes, db.total_changes());
    }
    #[test]
    fn creation_rows_share_the_byte_budget_with_saved_snapshot_contents() {
        let db = fixture();
        let candidate = "x".repeat(MAX_ROW - 2048);
        for id in 1..=4 {
            operation(
                &db,
                id,
                "removed",
                &format!("{ROOT}\\unrelated-{id}.jpg"),
                "applied",
            );
        }
        db.execute(
            "UPDATE xmp_operations SET candidate=?1,candidate_hash=?2",
            params![
                candidate,
                format!("{:x}", Sha256::digest(candidate.as_bytes()))
            ],
        )
        .unwrap();
        // The snapshot contents alone fit; valid creation metadata pushes the
        // combined inventory over the shared limit rather than a row limit.
        stamp(&db);
        for id in 1..=50 {
            creation(&db, "removed", id, 1);
        }
        let error = scan(&db, None, &selection(), &|| Ok(())).unwrap_err();
        assert!(
            error.contains("byte budget") || error.contains("8 MiB"),
            "{error}"
        );
    }
    #[test]
    fn version_two_fields_and_schema_presence_participate_in_freshness() {
        let db = fixture();
        creation(&db, "removed", 7, 1);
        let old = stamp(&db);
        db.execute_batch(
            "ALTER TABLE xmp_stage_creations ADD COLUMN intent_state TEXT;
            ALTER TABLE xmp_stage_creations ADD COLUMN intent_backup_name TEXT;
            ALTER TABLE xmp_stage_creations ADD COLUMN intent_decision_hash TEXT;",
        )
        .unwrap();
        assert_ne!(old, stamp(&db));
        db.execute_batch("UPDATE xmp_stage_creations SET format_version=2,intent_state='prepared'")
            .unwrap();
        let prepared = stamp(&db);
        db.execute(
            "UPDATE xmp_stage_creations SET intent_state='applying',intent_decision_hash=?1",
            ["a".repeat(64)],
        )
        .unwrap();
        assert_ne!(prepared, stamp(&db));
        let applying = stamp(&db);
        db.execute(
            "UPDATE xmp_stage_creations SET intent_decision_hash=?1",
            ["c".repeat(64)],
        )
        .unwrap();
        assert_ne!(applying, stamp(&db));
        let before_backup = stamp(&db);
        db.execute_batch(
            "UPDATE xmp_stage_creations SET intent_backup_name='.openphoto-xmp-original-7-123.bak'",
        )
        .unwrap();
        assert_ne!(before_backup, stamp(&db));
    }
    #[test]
    fn incomplete_or_oversized_saved_intent_is_not_ignored() {
        for mode in 0..3 {
            let db = fixture();
            creation(&db, "removed", 7, 1);
            if mode != 0 {
                db.execute_batch(
                    "ALTER TABLE xmp_stage_creations ADD COLUMN intent_state TEXT;
                    ALTER TABLE xmp_stage_creations ADD COLUMN intent_backup_name TEXT;
                    ALTER TABLE xmp_stage_creations ADD COLUMN intent_decision_hash TEXT;",
                )
                .unwrap();
            }
            match mode {
                0 => {
                    db.execute_batch("UPDATE xmp_stage_creations SET format_version=2")
                        .unwrap();
                }
                1 => {
                    db.execute_batch("UPDATE xmp_stage_creations SET intent_state='prepared'")
                        .unwrap();
                } // cannot silently downgrade populated fields
                _ => {
                    db.execute_batch("UPDATE xmp_stage_creations SET format_version=2,intent_state=zeroblob(1000000)").unwrap();
                }
            }
            assert!(scan(&db, None, &selection(), &|| Ok(())).is_err());
        }
    }
}
