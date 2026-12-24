//! Saved folder metadata and native selected-root observations; never open recorded paths.
use super::*;
impl Scan<'_> {
    pub(super) fn xmp_folder_references(&mut self, db: &Connection) -> Result<(), String> {
        if !self.table_present(db, "xmp_folder_bindings")? {
            return Ok(());
        }
        self.note("Recorded XMP folder bindings describe saved folder coverage, not media use, verified physical identity or current access");
        self.note("XMP folder identity matches compare stored values with retained selected-root observations; historical IDs can be reused and no historical continuity, parent-chain protection or access grant is established");
        if self
            .content
            .iter()
            .flatten()
            .any(|source| source.recorded_root_identity.is_none())
        {
            self.note("Some current originals lack a comparable selected-root identity; their XMP folder identity relationships were not checked");
        }
        let size="length(CAST(workspace AS BLOB))+length(CAST(root AS BLOB))+length(CAST(identity AS BLOB))";
        let bounded = |column: &str| format!("CASE WHEN {size}<=?1 THEN {column} END");
        let sql = format!(
            "SELECT {size},{},{},{} FROM xmp_folder_bindings ORDER BY workspace,root LIMIT 1001",
            bounded("workspace"),
            bounded("root"),
            bounded("identity")
        );
        let mut statement = db
            .prepare(&sql)
            .map_err(|_| "XMP folder-binding schema is unsupported")?;
        let mut rows = statement
            .query([MAX_ROW])
            .map_err(|_| "XMP folder-binding snapshot is unavailable")?;
        let mut seen = HashSet::new();
        while let Some(row) = rows
            .next()
            .map_err(|_| "XMP folder-binding row is unavailable")?
        {
            self.entry()?;
            let size: usize = row.get(0).map_err(|_| "Invalid XMP folder-binding size")?;
            if size > MAX_ROW || size > self.remaining {
                return Err("XMP folder bindings exceed the review byte budget".into());
            }
            let workspace: String = row.get(1).map_err(|_| "Invalid XMP binding workspace")?;
            let root: String = row.get(2).map_err(|_| "Invalid XMP binding folder")?;
            let identity: String = row.get(3).map_err(|_| "Invalid XMP binding identity")?;
            label(&workspace, 120)?;
            label(&identity, 256)?;
            let root_key = key(&root)?;
            if !seen.insert((workspace.clone(), root.clone())) {
                return Err("Duplicate recorded XMP folder binding".into());
            }
            self.record(
                &serde_json::to_vec(&(&workspace, &root, &identity)).map_err(|e| e.to_string())?,
            )?;
            for selected in 0..self.keys.len() {
                (self.check)()?;
                if self.keys[selected].inside(&root_key) {
                    self.add(
                        selected,
                        Reference {
                            kind: "xmp_folder_binding",
                            workspace_id: Some(workspace.clone()),
                            workspace_name: self
                                .names
                                .get(&workspace)
                                .filter(|name| !name.is_empty())
                                .cloned(),
                            name: "Recorded XMP folder binding".into(),
                            id: root.clone(),
                            revision: None,
                            history_id: None,
                            source_snapshot: None,
                        },
                    )?;
                    if self.content[selected]
                        .as_ref()
                        .and_then(|source| source.recorded_root_identity.as_ref())
                        .is_some_and(|observed| observed == &identity)
                        && key(&self.report.items[selected].root)? == root_key
                    {
                        self.add(
                            selected,
                            Reference {
                                kind: "xmp_folder_identity",
                                workspace_id: Some(workspace.clone()),
                                workspace_name: self
                                    .names
                                    .get(&workspace)
                                    .filter(|name| !name.is_empty())
                                    .cloned(),
                                name: "Observed XMP folder identity".into(),
                                id: root.clone(),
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
    use super::super::tests::{selection, settings, ROOT};
    use super::*;
    fn fixture() -> Connection {
        let db = settings();
        db.execute_batch(
            "CREATE TABLE xmp_folder_bindings(workspace TEXT,root TEXT,identity TEXT)",
        )
        .unwrap();
        db
    }
    fn insert(db: &Connection, workspace: &str, root: &str, identity: &str) {
        db.execute(
            "INSERT INTO xmp_folder_bindings VALUES(?1,?2,?3)",
            rusqlite::params![workspace, root, identity],
        )
        .unwrap();
    }
    fn observed(identity: Option<&str>) -> Vec<Option<ContentIdentity>> {
        vec![Some(ContentIdentity {
            spellings: vec![],
            bytes: 42,
            sha256: "a".repeat(64),
            recorded_xmp_identity: None,
            recorded_root_identity: identity.map(str::to_string),
        })]
    }
    #[test]
    fn folder_identity_evidence_requires_current_content_exact_selected_root_and_matching_value() {
        let db = fixture();
        insert(&db, "removed", ROOT, "1:2:3");
        let changes = db.total_changes();
        for (identity, matched) in [(Some("1:2:3"), true), (Some("1:2:4"), false), (None, false)] {
            let (report, _) =
                scan_with_content(&db, None, &selection(), &observed(identity), &|| Ok(()))
                    .unwrap();
            let refs: Vec<_> = report.items[0]
                .references
                .iter()
                .filter(|r| r.kind == "xmp_folder_identity")
                .collect();
            assert_eq!(!refs.is_empty(), matched);
            if let Some(reference) = refs.first() {
                assert_eq!(reference.id, ROOT);
                assert_eq!(reference.workspace_id.as_deref(), Some("removed"));
                assert!(
                    reference.workspace_name.is_none()
                        && reference.revision.is_none()
                        && reference.history_id.is_none()
                        && reference.source_snapshot.is_none()
                );
            }
            if identity.is_none() {
                assert!(report
                    .limitations
                    .iter()
                    .any(|note| note.contains("lack a comparable selected-root identity")));
            }
            assert!(!report.complete);
        }
        let (report, _) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        assert!(!report.items[0]
            .references
            .iter()
            .any(|r| r.kind == "xmp_folder_identity"));
        assert_eq!(db.total_changes(), changes);
    }
    #[test]
    fn folder_identity_evidence_preserves_case_records_and_never_infers_unselected_parent_identity()
    {
        let db = fixture();
        insert(&db, "old", ROOT, "1:2:3");
        insert(&db, "old", &ROOT.to_ascii_lowercase(), "1:2:3");
        insert(&db, "parent", "C:\\", "1:2:3");
        let (report, _) = scan_with_content(
            &db,
            None,
            &selection(),
            &observed(Some("1:2:3")),
            &|| Ok(()),
        )
        .unwrap();
        let refs: Vec<_> = report.items[0]
            .references
            .iter()
            .filter(|r| r.kind == "xmp_folder_identity")
            .collect();
        assert_eq!(refs.len(), 2);
        assert!(refs
            .iter()
            .all(|r| r.workspace_id.as_deref() == Some("old")));
        assert!(report
            .limitations
            .iter()
            .any(|note| note.contains("historical IDs can be reused")));
    }
    #[test]
    fn observed_folder_evidence_uses_the_shared_candidate_limit() {
        let db = fixture();
        for id in 0..127 {
            insert(&db, &format!("old-{id}"), ROOT, "1:2:3");
        }
        let content = observed(Some("1:2:3"));
        let (report, _) = scan_with_content(&db, None, &selection(), &content, &|| Ok(())).unwrap();
        assert_eq!(report.items[0].references.len(), 256);
        insert(&db, "extra", ROOT, "1:2:3");
        let changes = db.total_changes();
        assert!(
            scan_with_content(&db, None, &selection(), &content, &|| Ok(()))
                .unwrap_err()
                .contains("256 candidates")
        );
        assert_eq!(db.total_changes(), changes);
    }
    #[test]
    fn removed_workspace_binding_is_a_lexical_candidate_without_filesystem_access() {
        let db = fixture();
        insert(&db, "removed", ROOT, "1:2:3");
        let changes = db.total_changes();
        let (report, _) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        let refs: Vec<_> = report.items[0]
            .references
            .iter()
            .filter(|r| r.kind == "xmp_folder_binding")
            .collect();
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].workspace_id.as_deref(), Some("removed"));
        assert!(refs[0].workspace_name.is_none());
        assert_eq!(refs[0].id, ROOT);
        assert!(!report.complete);
        assert_eq!(db.total_changes(), changes);
    }
    #[test]
    fn neighboring_folders_do_not_match_and_case_alias_records_are_retained() {
        let db = fixture();
        insert(&db, "one", &format!("{ROOT}-other"), "1:2:3");
        insert(&db, "one", ROOT, "1:2:4");
        insert(&db, "one", &ROOT.to_ascii_lowercase(), "1:2:4");
        let (report, _) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        assert_eq!(
            report.items[0]
                .references
                .iter()
                .filter(|r| r.kind == "xmp_folder_binding")
                .count(),
            2
        );
    }
    #[test]
    fn unrelated_binding_changes_and_removal_change_the_fresh_fingerprint() {
        let db = fixture();
        insert(&db, "one", &format!("{ROOT}-other"), "1:2:3");
        let (_, a) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        db.execute("UPDATE xmp_folder_bindings SET identity='1:2:4'", [])
            .unwrap();
        let (_, b) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        assert_ne!(a, b);
        db.execute("DELETE FROM xmp_folder_bindings", []).unwrap();
        let (_, c) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        assert_ne!(b, c);
    }
    #[test]
    fn malformed_or_duplicate_bindings_fail_without_changes() {
        for (workspace, root, identity) in [
            ("", ROOT, "1:2:3"),
            ("one", "relative", "1:2:3"),
            ("one", ROOT, ""),
            ("one", ROOT, "\n"),
        ] {
            let db = fixture();
            insert(&db, workspace, root, identity);
            let changes = db.total_changes();
            assert!(scan(&db, None, &selection(), &|| Ok(())).is_err());
            assert_eq!(db.total_changes(), changes);
        }
        let db = fixture();
        insert(&db, "one", ROOT, "1:2:3");
        insert(&db, "one", ROOT, "1:2:4");
        assert!(scan(&db, None, &selection(), &|| Ok(())).is_err());
    }
    #[test]
    fn byte_record_and_candidate_limits_are_shared() {
        let db = fixture();
        insert(&db, "one", ROOT, &"x".repeat(MAX_ROW + 1));
        assert!(scan(&db, None, &selection(), &|| Ok(())).is_err());
        let db = fixture();
        for n in 0..1001 {
            insert(&db, &format!("w{n}"), &format!("{ROOT}-other"), "1:2:3");
        }
        assert!(scan(&db, None, &selection(), &|| Ok(()))
            .err()
            .unwrap()
            .contains("1000"));
        let db = fixture();
        for n in 0..257 {
            insert(&db, &format!("w{n}"), ROOT, "1:2:3");
        }
        assert!(scan(&db, None, &selection(), &|| Ok(()))
            .err()
            .unwrap()
            .contains("256"));
    }
    #[test]
    fn missing_partial_schema_and_cancellation_remain_explicit() {
        let db = settings();
        let (report, _) = scan(&db, None, &selection(), &|| Ok(())).unwrap();
        assert!(report
            .limitations
            .iter()
            .any(|note| note.contains("xmp_folder_bindings")));
        db.execute_batch("CREATE TABLE xmp_folder_bindings(workspace TEXT)")
            .unwrap();
        assert!(scan(&db, None, &selection(), &|| Ok(())).is_err());
        let db = fixture();
        insert(&db, "one", ROOT, "1:2:3");
        let changes = db.total_changes();
        assert!(scan(&db, None, &selection(), &|| Err("cancelled".into())).is_err());
        assert_eq!(db.total_changes(), changes);
    }
}
