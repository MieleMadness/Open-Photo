//! Bounded saved journal paths and snapshot byte integrity; never reconcile or apply.
use super::*;
impl Scan<'_> {
    pub(super) fn xmp_references(&mut self, db: &Connection) -> Result<(), String> {
        if !self.table_present(db, "xmp_operations")? {
            return Ok(());
        }
        self.note("Stored XMP snapshot hashes are checked; XML semantics, recovery/staging files, live folder identities and sidecar ownership are not checked");
        self.note("Recorded XMP source hashes are compared only for currently verified originals; matches may be copied content and do not prove physical identity, original location or sidecar ownership");
        self.note("Recorded XMP identity-and-hash matches use retained current source handles; historical IDs may be reused and do not prove past physical continuity, current access or sidecar ownership");
        if self
            .content
            .iter()
            .flatten()
            .any(|source| source.recorded_xmp_identity.is_none())
        {
            self.note("Some current originals lack a comparable Windows source identity; their recorded XMP identity relationships were not checked");
        }
        if self.content.iter().any(Option::is_none) {
            self.note("Some originals lack current verified content; their XMP source-hash references were not checked");
        }
        let columns = [
            "identity",
            "source_identity",
            "root_identity",
            "source_hash",
            "decision_hash",
            "backup_name",
        ];
        let mut present = Vec::new();
        for column in columns {
            let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('xmp_operations') WHERE name=?1)",[column],|row|row.get(0)).map_err(|_|"XMP binding schema is unavailable")?;
            self.record(column.as_bytes())?;
            self.record(if exists { b"present" } else { b"absent" })?;
            if !exists {
                self.note("Some recorded XMP recovery/binding fields are unavailable; those fields were not checked");
            }
            present.push(exists);
        }
        let mut size=String::from("length(CAST(workspace AS BLOB))+length(CAST(root AS BLOB))+length(CAST(path AS BLOB))+length(CAST(state AS BLOB))+length(CAST(candidate_hash AS BLOB))+coalesce(length(CAST(original_hash AS BLOB)),0)+coalesce(length(CAST(original AS BLOB)),0)+length(CAST(candidate AS BLOB))");
        for (column, exists) in columns.iter().zip(&present) {
            if *exists {
                size.push_str(&format!("+coalesce(length(CAST({column} AS BLOB)),0)"));
            }
        }
        let bounded = |column: &str| format!("CASE WHEN {size}<=?1 THEN {column} END");
        let extras = columns
            .iter()
            .zip(&present)
            .map(|(name, exists)| {
                if *exists {
                    bounded(name)
                } else {
                    "NULL".into()
                }
            })
            .collect::<Vec<_>>()
            .join(",");
        let sql = format!(
            "SELECT id,{size},{},{},{},{},{},{},{},{},{extras} FROM xmp_operations ORDER BY id",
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
        let mut previous = None;
        while let Some(row) = rows.next().map_err(|_| "XMP journal row is unavailable")? {
            let id: i64 = row.get(0).map_err(|_| "Invalid XMP journal identity")?;
            let size: usize = row
                .get(1)
                .map_err(|_| "Invalid XMP journal metadata size")?;
            self.library_row(
                size,
                MAX_ROW,
                "XMP journal identity or metadata exceeds review limits",
            )?;
            if repeated(&mut previous, id) || id <= 0 || id > 9_007_199_254_740_991 {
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
            let mut bindings = Vec::new();
            for index in 10..16 {
                let value: Option<String> =
                    row.get(index).map_err(|_| "Invalid recorded XMP binding")?;
                bindings.push(value);
            }
            for (index, value) in bindings.iter().enumerate() {
                if let Some(value) = value {
                    if index == 3 || index == 4 {
                        if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
                            return Err("Invalid recorded XMP source or decision hash".into());
                        }
                    } else {
                        label(value, 256)?;
                    }
                }
            }
            if bindings[3].is_none() {
                self.note("Some retained XMP operations have no recorded source hash; their source-content relationships cannot be checked");
            }
            if bindings[1].is_none() {
                self.note("Some retained XMP operations have no recorded source identity; their identity relationships cannot be checked");
            }
            if let Some(name) = &bindings[5] {
                let prefix = format!(".openphoto-xmp-original-{id}-");
                let pid = name
                    .strip_prefix(&prefix)
                    .and_then(|name| name.strip_suffix(".bak"))
                    .ok_or("Unsafe recorded XMP recovery filename")?;
                if pid.is_empty() || pid.len() > 20 || !pid.bytes().all(|b| b.is_ascii_digit()) {
                    return Err("Unsafe recorded XMP recovery filename".into());
                }
                if original.is_none() {
                    return Err("Recorded XMP recovery original has no saved snapshot".into());
                }
                self.note("Recorded XMP recovery originals are referenced; their files, contents and ownership are not checked");
            }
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
            self.stream(
                &serde_json::to_vec(&(
                    id,
                    &workspace,
                    &root,
                    &path,
                    &state,
                    &hash,
                    &original_hash,
                    &bindings,
                ))
                .map_err(|e| e.to_string())?,
            )?;
            self.stream(original.as_deref().unwrap_or("").as_bytes())?;
            self.stream(candidate.as_bytes())?;
            self.xmp_paths.insert(
                id,
                XmpJournalPath {
                    workspace: workspace.clone(),
                    selected: self
                        .keys
                        .iter()
                        .enumerate()
                        .filter_map(|(index, key)| key.is(&path_key).then_some(index))
                        .collect(),
                },
            );
            for selected in 0..self.keys.len() {
                (self.check)()?;
                if self.keys[selected].is(&path_key) {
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
                if self.content[selected].as_ref().is_some_and(|current| {
                    bindings[3]
                        .as_ref()
                        .is_some_and(|hash| hash.eq_ignore_ascii_case(&current.sha256))
                }) {
                    let identity_matches = self.content[selected].as_ref().is_some_and(|current| {
                        bindings[1]
                            .as_ref()
                            .zip(current.recorded_xmp_identity.as_ref())
                            .is_some_and(|(recorded, observed)| recorded == observed)
                    });
                    self.add(
                        selected,
                        Reference {
                            kind: "xmp_source_hash",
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
                    if identity_matches {
                        self.add(
                            selected,
                            Reference {
                                kind: "xmp_source_identity",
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
            "INSERT INTO xmp_operations(id,workspace,root,path,state,candidate_hash,original,candidate,original_hash) VALUES(?1,'removed',?2,?3,?4,?5,NULL,'<xmp/>',NULL)",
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
    fn oversized_rows_are_refused_and_other_files_do_not_use_up_the_limits() {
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
        assert!(scan(&db, None, &selection(), &|| Ok(())).is_ok());
        // Every saved snapshot is still checked, not only the first thousand.
        db.execute(
            "UPDATE xmp_operations SET candidate='changed' WHERE id=1001",
            [],
        )
        .unwrap();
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
    fn one_oversized_payload_is_refused_but_other_files_do_not_share_a_total() {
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
        // 9 MiB of history for another file used to stop the review.
        let (_, before) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        // The last payload is still read and compared with its recorded hash.
        db.execute(
            "UPDATE xmp_operations SET candidate=candidate||'y' WHERE id=9",
            [],
        )
        .unwrap();
        assert!(scan(&db, None, &selection(), &|| Ok(())).is_err());
        db.execute("DELETE FROM xmp_operations WHERE id=9", [])
            .unwrap();
        assert_ne!(before, scan(&db, None, &selection(), &|| Ok(())).unwrap().1);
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
    fn modern() -> Connection {
        let db = fixture();
        for column in [
            "identity",
            "source_identity",
            "root_identity",
            "source_hash",
            "decision_hash",
            "backup_name",
        ] {
            db.execute_batch(&format!(
                "ALTER TABLE xmp_operations ADD COLUMN {column} TEXT"
            ))
            .unwrap();
        }
        db
    }
    fn xmp_refs(report: &Impact, item: usize) -> Vec<&Reference> {
        report.items[item]
            .references
            .iter()
            .filter(|r| r.kind.starts_with("xmp_"))
            .collect()
    }
    fn source_hash(db: &Connection, value: &str) {
        db.execute("UPDATE xmp_operations SET source_hash=?1", [value])
            .unwrap();
    }
    fn identity_content(hash: &str, identity: Option<&str>) -> Vec<Option<ContentIdentity>> {
        let mut content = verified(hash);
        content[0].as_mut().unwrap().recorded_xmp_identity = identity.map(str::to_string);
        content
    }
    #[test]
    fn identity_candidates_require_both_recorded_values_and_current_observations() {
        let db = modern();
        insert(
            &db,
            7,
            &format!("{}\\older.jpg", super::super::tests::ROOT),
            "applied",
        );
        source_hash(&db, &"A".repeat(64));
        db.execute("UPDATE xmp_operations SET source_identity='1:2:3'", [])
            .unwrap();
        let changes = db.total_changes();
        for (hash, identity, matched) in [
            (&"a".repeat(64), Some("1:2:3"), true),
            (&"b".repeat(64), Some("1:2:3"), false),
            (&"a".repeat(64), Some("1:2:4"), false),
            (&"a".repeat(64), None, false),
        ] {
            let (report, _) = scan_with_content(
                &db,
                None,
                &selection(),
                &identity_content(hash, identity),
                &|| Ok(()),
            )
            .unwrap();
            assert_eq!(
                xmp_refs(&report, 0)
                    .iter()
                    .any(|r| r.kind == "xmp_source_identity"),
                matched
            );
            if identity.is_none() {
                assert!(report
                    .limitations
                    .iter()
                    .any(|note| note.contains("lack a comparable Windows source identity")));
            }
        }
        let (report, _) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        assert!(xmp_refs(&report, 0).is_empty());
        assert_eq!(db.total_changes(), changes);
        db.execute("UPDATE xmp_operations SET source_identity=NULL", [])
            .unwrap();
        let (report, _) = scan_with_content(
            &db,
            None,
            &selection(),
            &identity_content(&"a".repeat(64), Some("1:2:3")),
            &|| Ok(()),
        )
        .unwrap();
        assert_eq!(xmp_refs(&report, 0).len(), 1);
        assert!(report
            .limitations
            .iter()
            .any(|note| note.contains("no recorded source identity")));
    }
    #[test]
    fn all_retained_states_can_have_separate_identity_and_hash_evidence() {
        let db = modern();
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
            insert(
                &db,
                (index + 1) as i64,
                &format!("{}\\older.jpg", super::super::tests::ROOT),
                state,
            );
        }
        source_hash(&db, &"a".repeat(64));
        db.execute("UPDATE xmp_operations SET source_identity='1:2:3'", [])
            .unwrap();
        let (report, _) = scan_with_content(
            &db,
            None,
            &selection(),
            &identity_content(&"a".repeat(64), Some("1:2:3")),
            &|| Ok(()),
        )
        .unwrap();
        assert_eq!(xmp_refs(&report, 0).len(), 20);
        let identities: Vec<_> = xmp_refs(&report, 0)
            .into_iter()
            .filter(|r| r.kind == "xmp_source_identity")
            .collect();
        assert_eq!(identities.len(), 10);
        assert!(identities
            .iter()
            .all(|r| r.workspace_id.as_deref() == Some("removed")
                && r.workspace_name.is_none()
                && r.revision.is_none()
                && r.history_id.is_none()
                && r.source_snapshot.is_none()));
        assert!(report
            .limitations
            .iter()
            .any(|note| note.contains("historical IDs may be reused")));
        assert!(!report.complete);
    }
    #[test]
    fn identity_evidence_shares_the_global_candidate_limit_without_partial_success() {
        let db = modern();
        for id in 1..=127 {
            insert(
                &db,
                id,
                &format!("{}\\older.jpg", super::super::tests::ROOT),
                "applied",
            );
        }
        source_hash(&db, &"a".repeat(64));
        db.execute("UPDATE xmp_operations SET source_identity='1:2:3'", [])
            .unwrap();
        let content = identity_content(&"a".repeat(64), Some("1:2:3"));
        let (report, _) = scan_with_content(&db, None, &selection(), &content, &|| Ok(())).unwrap();
        assert_eq!(report.items[0].references.len(), 256);
        insert(
            &db,
            128,
            &format!("{}\\older.jpg", super::super::tests::ROOT),
            "applied",
        );
        source_hash(&db, &"a".repeat(64));
        db.execute("UPDATE xmp_operations SET source_identity='1:2:3'", [])
            .unwrap();
        let changes = db.total_changes();
        assert!(
            scan_with_content(&db, None, &selection(), &content, &|| Ok(()))
                .unwrap_err()
                .contains("256 candidates")
        );
        assert_eq!(db.total_changes(), changes);
    }
    fn verified(hash: &str) -> Vec<Option<ContentIdentity>> {
        vec![Some(ContentIdentity {
            spellings: vec![],
            recorded_xmp_identity: None,
            recorded_root_identity: None,
            bytes: 42,
            sha256: hash.into(),
        })]
    }
    #[test]
    fn recorded_source_hashes_find_retained_operations_at_other_paths() {
        let db = modern();
        let selected = selection();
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
            insert(
                &db,
                (index + 1) as i64,
                &format!("{}\\elsewhere.jpg", super::super::tests::ROOT),
                state,
            );
        }
        source_hash(&db, &"A".repeat(64));
        let changes = db.total_changes();
        let (report, _) =
            scan_with_content(&db, None, &selected, &verified(&"a".repeat(64)), &|| Ok(()))
                .unwrap();
        assert_eq!(xmp_refs(&report, 0).len(), 10);
        assert!(xmp_refs(&report, 0)
            .iter()
            .all(|reference| reference.kind == "xmp_source_hash"
                && reference.workspace_id.as_deref() == Some("removed")
                && reference.workspace_name.is_none()
                && reference.revision.is_none()
                && reference.history_id.is_none()
                && reference.source_snapshot.is_none()));
        assert!(!report.complete);
        assert!(report
            .limitations
            .iter()
            .any(|note| note.contains("may be copied content")));
        assert_eq!(db.total_changes(), changes);
    }
    #[test]
    fn path_and_source_hash_evidence_remain_separate_candidates() {
        let db = modern();
        insert(&db, 7, &selection()[0].path, "prepared");
        source_hash(&db, &"a".repeat(64));
        let (report, _) =
            scan_with_content(&db, None, &selection(), &verified(&"a".repeat(64)), &|| {
                Ok(())
            })
            .unwrap();
        let kinds: Vec<_> = xmp_refs(&report, 0)
            .iter()
            .map(|reference| reference.kind)
            .collect();
        assert_eq!(kinds, ["xmp_operation", "xmp_source_hash"]);
        let (report, _) =
            scan_with_content(&db, None, &selection(), &verified(&"b".repeat(64)), &|| {
                Ok(())
            })
            .unwrap();
        assert_eq!(xmp_refs(&report, 0).len(), 1);
        assert_eq!(xmp_refs(&report, 0)[0].kind, "xmp_operation");
    }
    #[test]
    fn unverified_missing_and_legacy_hashes_never_produce_content_candidates() {
        let db = modern();
        insert(&db, 7, &selection()[0].path, "prepared");
        source_hash(&db, &"a".repeat(64));
        let (report, _) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        assert!(report
            .limitations
            .iter()
            .any(|note| note.contains("their XMP source-hash references were not checked")));
        assert_eq!(xmp_refs(&report, 0).len(), 1);
        db.execute("UPDATE xmp_operations SET source_hash=NULL", [])
            .unwrap();
        let (report, _) =
            scan_with_content(&db, None, &selection(), &verified(&"a".repeat(64)), &|| {
                Ok(())
            })
            .unwrap();
        assert_eq!(xmp_refs(&report, 0).len(), 1);
        let legacy = fixture();
        insert(&legacy, 7, &selection()[0].path, "prepared");
        let (report, _) = scan_with_content(
            &legacy,
            None,
            &selection(),
            &verified(&"a".repeat(64)),
            &|| Ok(()),
        )
        .unwrap();
        assert_eq!(xmp_refs(&report, 0).len(), 1);
    }
    #[test]
    fn matching_hashes_apply_to_each_verified_copy_without_claiming_aliases() {
        let db = modern();
        insert(&db, 7, &selection()[0].path, "applied");
        source_hash(&db, &"a".repeat(64));
        let mut selected = selection();
        let mut copy = selected[0].clone();
        copy.path = format!("{}\\copy.jpg", super::super::tests::ROOT);
        selected.push(copy.clone());
        copy.path = format!("{}\\unverified.jpg", super::super::tests::ROOT);
        selected.push(copy);
        let mut content = verified(&"a".repeat(64));
        content.extend([
            Some(ContentIdentity {
                spellings: vec![],
                recorded_xmp_identity: None,
                recorded_root_identity: None,
                bytes: 99,
                sha256: "a".repeat(64),
            }),
            None,
        ]);
        let (report, _) = scan_with_content(&db, None, &selected, &content, &|| Ok(())).unwrap();
        assert_eq!(xmp_refs(&report, 0).len(), 2);
        assert_eq!(xmp_refs(&report, 1).len(), 1);
        assert_eq!(xmp_refs(&report, 1)[0].kind, "xmp_source_hash");
        assert!(xmp_refs(&report, 2).is_empty());
    }
    #[test]
    fn source_hash_matches_share_the_existing_candidate_limit() {
        let db = modern();
        for id in 1..=257 {
            insert(
                &db,
                id,
                &format!("{}\\elsewhere.jpg", super::super::tests::ROOT),
                "applied",
            );
        }
        source_hash(&db, &"a".repeat(64));
        let changes = db.total_changes();
        assert!(
            scan_with_content(&db, None, &selection(), &verified(&"a".repeat(64)), &|| Ok(
                ()
            ))
            .unwrap_err()
            .contains("256 candidates")
        );
        assert_eq!(db.total_changes(), changes);
    }
    #[test]
    fn source_hash_changes_invalidate_the_scan_even_when_neither_value_matches() {
        let db = modern();
        insert(
            &db,
            7,
            &format!("{}\\elsewhere.jpg", super::super::tests::ROOT),
            "applied",
        );
        source_hash(&db, &"a".repeat(64));
        let (_, before) =
            scan_with_content(&db, None, &selection(), &verified(&"c".repeat(64)), &|| {
                Ok(())
            })
            .unwrap();
        source_hash(&db, &"b".repeat(64));
        let (_, after) =
            scan_with_content(&db, None, &selection(), &verified(&"c".repeat(64)), &|| {
                Ok(())
            })
            .unwrap();
        assert_ne!(before, after);
    }
    fn original(db: &Connection) {
        db.execute(
            "UPDATE xmp_operations SET original='retained',original_hash=?1",
            [format!("{:x}", Sha256::digest(b"retained"))],
        )
        .unwrap();
    }
    #[test]
    fn recorded_recovery_names_are_bounded_without_opening_files() {
        let db = modern();
        insert(&db, 7, &selection()[0].path, "applied");
        original(&db);
        db.execute("UPDATE xmp_operations SET backup_name='.openphoto-xmp-original-7-42.bak',source_identity='1:2:3',root_identity='1:2:4'",[]).unwrap();
        let changes = db.total_changes();
        let (report, _) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        assert_eq!(db.total_changes(), changes);
        assert!(report
            .limitations
            .iter()
            .any(|note| note.contains("their files, contents and ownership are not checked")));
    }
    #[test]
    fn unsafe_or_cross_operation_recovery_names_fail_even_without_path_matches() {
        for name in [
            "../saved.bak",
            "C:\\outside.bak",
            ".openphoto-xmp-original-8-42.bak",
            ".openphoto-xmp-original-7-.bak",
            ".openphoto-xmp-original-7-42:stream.bak",
            ".openphoto-xmp-original-7-123456789012345678901.bak",
        ] {
            let db = modern();
            insert(
                &db,
                7,
                &format!("{}\\other.jpg", super::super::tests::ROOT),
                "applied",
            );
            original(&db);
            db.execute("UPDATE xmp_operations SET backup_name=?1", [name])
                .unwrap();
            assert!(scan(&db, None, &selection(), &|| Ok(())).is_err());
        }
    }
    #[test]
    fn recovery_reference_requires_a_retained_original_snapshot() {
        let db = modern();
        insert(&db, 7, &selection()[0].path, "applied");
        db.execute(
            "UPDATE xmp_operations SET backup_name='.openphoto-xmp-original-7-42.bak'",
            [],
        )
        .unwrap();
        assert!(scan(&db, None, &selection(), &|| Ok(())).is_err());
    }
    #[test]
    fn every_recorded_binding_and_recovery_field_changes_the_fresh_fingerprint() {
        for (column, value) in [
            ("identity", "1:2:3"),
            ("source_identity", "1:2:3"),
            ("root_identity", "1:2:3"),
            ("source_hash", &"a".repeat(64)),
            ("decision_hash", &"b".repeat(64)),
            ("backup_name", ".openphoto-xmp-original-7-42.bak"),
        ] {
            let db = modern();
            insert(
                &db,
                7,
                &format!("{}\\other.jpg", super::super::tests::ROOT),
                "applied",
            );
            original(&db);
            let (_, before) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
            db.execute(&format!("UPDATE xmp_operations SET {column}=?1"), [value])
                .unwrap();
            let (_, after) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
            assert_ne!(before, after);
        }
    }
    #[test]
    fn legacy_missing_fields_are_explicit_and_schema_changes_invalidate_snapshots() {
        let db = fixture();
        insert(&db, 7, &selection()[0].path, "prepared");
        let (report, before) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        assert!(
            report
                .limitations
                .iter()
                .any(|note| note
                    .contains("Some recorded XMP recovery/binding fields are unavailable"))
        );
        db.execute_batch("ALTER TABLE xmp_operations ADD COLUMN source_hash TEXT")
            .unwrap();
        let (_, after) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        assert_ne!(before, after);
    }
    #[test]
    fn malformed_and_oversized_binding_values_fail_without_modification() {
        for (column, value) in [
            ("source_hash", "bad".into()),
            ("decision_hash", "x".repeat(64)),
            ("root_identity", "\n".into()),
            ("source_identity", "x".repeat(257)),
            ("identity", "x".repeat(MAX_ROW + 1)),
        ] {
            let db = modern();
            insert(&db, 7, &selection()[0].path, "prepared");
            db.execute(&format!("UPDATE xmp_operations SET {column}=?1"), [value])
                .unwrap();
            let changes = db.total_changes();
            assert!(scan(&db, None, &selection(), &|| Ok(())).is_err());
            assert_eq!(db.total_changes(), changes);
        }
    }
}
