//! Bounded saved journal paths and snapshot byte integrity; never reconcile or apply.
use super::*;
impl Scan<'_> {
    pub(super) fn xmp_references(&mut self, db: &Connection) -> Result<(), String> {
        if !self.table_present(db, "xmp_operations")? {
            return Ok(());
        }
        self.note("Stored XMP snapshot hashes are checked; XML semantics, staging files, folder identities and sidecar ownership are not checked");
        let size="length(CAST(workspace AS BLOB))+length(CAST(root AS BLOB))+length(CAST(path AS BLOB))+length(CAST(state AS BLOB))+length(CAST(candidate_hash AS BLOB))+coalesce(length(CAST(original_hash AS BLOB)),0)+coalesce(length(CAST(original AS BLOB)),0)+length(CAST(candidate AS BLOB))";
        let bounded = |column: &str| format!("CASE WHEN {size}<=?1 THEN {column} END");
        let sql = format!(
            "SELECT id,{size},{},{},{},{},{},{},{},{} FROM xmp_operations ORDER BY id LIMIT 1001",
            bounded("workspace"),
            bounded("root"),
            bounded("path"),
            bounded("state"),
            bounded("candidate_hash"),
            bounded("original_hash"),
            bounded("original"),
            bounded("candidate")
        );
        let mut statement = db
            .prepare(&sql)
            .map_err(|_| "XMP journal metadata schema is unsupported")?;
        let mut rows = statement
            .query([MAX_ROW])
            .map_err(|_| "XMP journal metadata is unavailable")?;
        let mut ids = HashSet::new();
        while let Some(row) = rows.next().map_err(|_| "XMP journal row is unavailable")? {
            self.entry()?;
            let id: i64 = row.get(0).map_err(|_| "Invalid XMP journal identity")?;
            let size: usize = row
                .get(1)
                .map_err(|_| "Invalid XMP journal metadata size")?;
            if !ids.insert(id)
                || id <= 0
                || id > 9_007_199_254_740_991
                || size > MAX_ROW
                || size > self.remaining
            {
                return Err("XMP journal identity or metadata exceeds review limits".into());
            }
            let workspace: String = row.get(2).map_err(|_| "Invalid XMP journal workspace")?;
            let root: String = row.get(3).map_err(|_| "Invalid XMP journal folder")?;
            let path: String = row.get(4).map_err(|_| "Invalid XMP journal path")?;
            let state: String = row.get(5).map_err(|_| "Invalid XMP journal state")?;
            let hash: String = row
                .get(6)
                .map_err(|_| "Invalid XMP journal candidate hash")?;
            let original_hash: Option<String> =
                row.get(7).map_err(|_| "Invalid XMP original hash")?;
            let original: Option<String> =
                row.get(8).map_err(|_| "Invalid XMP original snapshot")?;
            let candidate: String = row.get(9).map_err(|_| "Invalid XMP candidate snapshot")?;
            let digest = |text: &str| format!("{:x}", Sha256::digest(text.as_bytes()));
            (self.check)()?;
            if digest(&candidate) != hash || original.as_deref().map(digest) != original_hash {
                return Err(
                    "Stored XMP snapshot failed its integrity check; review saved changes".into(),
                );
            }
            (self.check)()?;
            label(&workspace, 120)?;
            let root_key = key(&root)?;
            let path_key = key(&path)?;
            if !within(&path_key, &root_key)
                || hash.len() != 64
                || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err("XMP journal path or candidate identity needs repair".into());
            }
            let name = match state.as_str() {
                "prepared" | "review_required" => "Pending XMP proposal",
                "applying" | "backed_up" | "restoring" => "Interrupted XMP operation",
                "published" | "applied" | "restored" => "Completed XMP operation",
                "cancelled" | "kept_external" => "Retained XMP decision",
                _ => return Err("Unsupported XMP journal state".into()),
            };
            self.record(
                &serde_json::to_vec(&(id, &workspace, &root, &path, &state, &hash, &original_hash))
                    .map_err(|e| e.to_string())?,
            )?;
            self.record(original.as_deref().unwrap_or("").as_bytes())?;
            self.record(candidate.as_bytes())?;
            for selected in 0..self.keys.len() {
                if self.keys[selected] == path_key {
                    self.add(
                        selected,
                        Reference {
                            kind: "xmp_operation",
                            workspace_id: Some(workspace.clone()),
                            workspace_name: self
                                .names
                                .get(&workspace)
                                .filter(|name| !name.is_empty())
                                .cloned(),
                            name: name.into(),
                            id: id.to_string(),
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
    use super::super::tests::{selection, settings};
    use super::*;
    fn fixture() -> Connection {
        let db = settings();
        db.execute_batch("CREATE TABLE xmp_operations(id INTEGER PRIMARY KEY,workspace TEXT,root TEXT,path TEXT,state TEXT,candidate_hash TEXT,original TEXT,candidate TEXT,original_hash TEXT)").unwrap();
        db
    }
    fn insert(db: &Connection, id: i64, path: &str, state: &str) {
        db.execute(
            "INSERT INTO xmp_operations VALUES(?1,'removed',?2,?3,?4,?5,NULL,'<xmp/>',NULL)",
            rusqlite::params![
                id,
                super::super::tests::ROOT,
                path,
                state,
                format!("{:x}", Sha256::digest(b"<xmp/>"))
            ],
        )
        .unwrap();
    }
    #[test]
    fn current_and_retained_journal_paths_have_verified_snapshot_bytes() {
        let db = fixture();
        let selected = selection();
        for (i, state) in [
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
            insert(&db, (i + 1) as i64, &selected[0].path, state);
        }
        let changes = db.total_changes();
        let (report, _) = scan(&db, None, &selected, &|| Ok(())).unwrap();
        let refs: Vec<_> = report.items[0]
            .references
            .iter()
            .filter(|r| r.kind == "xmp_operation")
            .collect();
        assert_eq!(refs.len(), 10);
        assert!(refs
            .iter()
            .all(|r| r.workspace_id.as_deref() == Some("removed")
                && r.workspace_name.is_none()
                && r.revision.is_none()
                && r.history_id.is_none()));
        assert!(!report.complete);
        assert_eq!(db.total_changes(), changes);
    }
    #[test]
    fn metadata_changes_outside_selected_matches_change_the_snapshot() {
        let db = fixture();
        insert(
            &db,
            1,
            &format!("{}\\other.jpg", super::super::tests::ROOT),
            "prepared",
        );
        let (_, a) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        db.execute("UPDATE xmp_operations SET state='cancelled'", [])
            .unwrap();
        let (_, b) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        assert_ne!(a, b);
    }
    #[test]
    fn invalid_metadata_and_future_states_fail_instead_of_hiding_rows() {
        for sql in [
            "UPDATE xmp_operations SET state='future'",
            "UPDATE xmp_operations SET candidate_hash='bad'",
            "UPDATE xmp_operations SET path='relative.jpg'",
            "UPDATE xmp_operations SET id=0",
        ] {
            let db = fixture();
            insert(&db, 1, &selection()[0].path, "prepared");
            db.execute(sql, []).unwrap();
            assert!(scan(&db, None, &selection(), &|| Ok(())).is_err());
        }
    }
    #[test]
    fn oversized_rows_and_record_counts_are_bounded() {
        let db = fixture();
        insert(&db, 1, &selection()[0].path, "prepared");
        db.execute(
            "UPDATE xmp_operations SET workspace=replace(hex(zeroblob(1100000)),'0','a')",
            [],
        )
        .unwrap();
        assert!(scan(&db, None, &selection(), &|| Ok(())).is_err());
        let db = fixture();
        for id in 1..=1001 {
            insert(
                &db,
                id,
                &format!("{}\\other.jpg", super::super::tests::ROOT),
                "prepared",
            );
        }
        assert!(scan(&db, None, &selection(), &|| Ok(())).is_err());
    }
    #[test]
    fn candidate_limit_is_shared_with_other_reference_kinds() {
        let db = fixture();
        for id in 1..=257 {
            insert(&db, id, &selection()[0].path, "prepared");
        }
        assert!(scan(&db, None, &selection(), &|| Ok(()))
            .err()
            .unwrap()
            .contains("256"));
    }
    #[test]
    fn missing_or_partial_schema_stays_explicit() {
        let db = settings();
        let (report, _) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        assert!(report
            .limitations
            .iter()
            .any(|n| n.contains("xmp_operations")));
        db.execute_batch("CREATE TABLE xmp_operations(id INTEGER)")
            .unwrap();
        assert!(scan(&db, None, &selection(), &|| Ok(())).is_err());
    }
    #[test]
    fn tampered_or_inconsistent_snapshots_fail_even_for_nonmatching_paths() {
        for sql in [
            "UPDATE xmp_operations SET candidate='tampered'",
            "UPDATE xmp_operations SET original='orphan snapshot'",
            "UPDATE xmp_operations SET original_hash='unpaired hash'",
            "UPDATE xmp_operations SET candidate=NULL",
        ] {
            let db = fixture();
            insert(
                &db,
                1,
                &format!("{}\\other.jpg", super::super::tests::ROOT),
                "prepared",
            );
            db.execute(sql, []).unwrap();
            assert!(scan(&db, None, &selection(), &|| Ok(())).is_err());
        }
    }
    #[test]
    fn valid_original_bytes_are_checked_without_requiring_managed_xml() {
        let db = fixture();
        insert(&db, 1, &selection()[0].path, "review_required");
        let original = "Foreign or damaged XML retained for review: <";
        db.execute(
            "UPDATE xmp_operations SET original=?1,original_hash=?2",
            rusqlite::params![
                original,
                format!("{:x}", Sha256::digest(original.as_bytes()))
            ],
        )
        .unwrap();
        let changes = db.total_changes();
        assert!(scan(&db, None, &selection(), &|| Ok(())).is_ok());
        assert_eq!(db.total_changes(), changes);
        let saved: String = db
            .query_row("SELECT original FROM xmp_operations", [], |row| row.get(0))
            .unwrap();
        assert_eq!(saved, original);
    }
    #[test]
    fn consistent_payload_and_hash_changes_alter_the_fresh_snapshot() {
        let db = fixture();
        insert(
            &db,
            1,
            &format!("{}\\other.jpg", super::super::tests::ROOT),
            "prepared",
        );
        let (_, before) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        db.execute(
            "UPDATE xmp_operations SET candidate='changed',candidate_hash=?1",
            [format!("{:x}", Sha256::digest(b"changed"))],
        )
        .unwrap();
        let (_, after) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        assert_ne!(before, after);
    }
    #[test]
    fn payloads_share_row_and_total_scan_budgets() {
        let db = fixture();
        insert(&db, 1, &selection()[0].path, "prepared");
        db.execute("UPDATE xmp_operations SET candidate=zeroblob(2100000)", [])
            .unwrap();
        assert!(scan(&db, None, &selection(), &|| Ok(())).is_err());
        let db = fixture();
        let payload = "x".repeat(1024 * 1024);
        let hash = format!("{:x}", Sha256::digest(payload.as_bytes()));
        for id in 1..=9 {
            insert(
                &db,
                id,
                &format!("{}\\other.jpg", super::super::tests::ROOT),
                "prepared",
            );
        }
        db.execute(
            "UPDATE xmp_operations SET candidate=?1,candidate_hash=?2",
            rusqlite::params![payload, hash],
        )
        .unwrap();
        assert!(scan(&db, None, &selection(), &|| Ok(())).is_err());
    }
    #[test]
    fn absent_and_empty_originals_have_distinct_valid_snapshots() {
        let db = fixture();
        insert(&db, 1, &selection()[0].path, "prepared");
        let (_, before) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        db.execute(
            "UPDATE xmp_operations SET original='',original_hash=?1",
            [format!("{:x}", Sha256::digest(b""))],
        )
        .unwrap();
        let (_, after) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        assert_ne!(before, after);
    }
    #[test]
    fn cancellation_never_changes_the_journal() {
        let db = fixture();
        insert(&db, 1, &selection()[0].path, "prepared");
        let changes = db.total_changes();
        assert!(scan(&db, None, &selection(), &|| Err("cancelled".into())).is_err());
        assert_eq!(db.total_changes(), changes);
    }
}
