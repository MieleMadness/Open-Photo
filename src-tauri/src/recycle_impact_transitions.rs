//! Transition snapshots match verified content only. Historical folders are never inferred.
use super::*;
use crate::video_workspace::transitions as store;

struct Base {
    project: crate::video_sequence::Sequence,
    matches: Vec<usize>,
}

type BaseKey = (String, String, String);

impl Scan<'_> {
    pub(super) fn transition_references(&mut self, db: &Connection) -> Result<(), String> {
        (self.check)()?;
        self.record(b"transition inventory v1")?;
        let present = store::store_schema_present(db).map_err(|_| {
            "Transition reference storage is incomplete or unsupported; preserve it for review"
        })?;
        self.record(if present { b"present" } else { b"absent" })?;
        if !present {
            self.note(
                "No supported transition storage is present; no transition records were inspected",
            );
            return Ok(());
        }
        self.note("Transition candidates match verified bytes and SHA-256 only; original folders, physical identity and current access are not recorded or inferred");
        if self.content.iter().any(Option::is_none) {
            self.note("Some selected originals lack a current verified content identity; transition content matching for those originals is unavailable");
        }
        self.note("A content mismatch does not exclude path usage or earlier file versions; historical transition source locations remain unresolved");
        let heads = self.transition_heads(db)?;
        let bases = self.transition_bases(db)?;
        self.transition_revisions(db, &heads, &bases)
    }
    fn transition_heads(
        &mut self,
        db: &Connection,
    ) -> Result<BTreeMap<(String, String), u64>, String> {
        self.record(b"workspace_transition_heads")?;
        let size = "length(CAST(workspace AS BLOB))+length(CAST(project_id AS BLOB))";
        let sql=format!("SELECT {size},CASE WHEN {size}<=?1 THEN workspace END,CASE WHEN {size}<=?1 THEN project_id END,revision FROM workspace_transition_heads ORDER BY rowid LIMIT 1001");
        let mut statement = db
            .prepare(&sql)
            .map_err(|_| "Transition head schema is unsupported")?;
        let mut rows = statement
            .query([MAX_ROW])
            .map_err(|_| "Transition heads are unavailable")?;
        let mut heads = BTreeMap::new();
        while let Some(row) = rows.next().map_err(|_| "Transition head is unavailable")? {
            self.entry()?;
            let size: usize = row.get(0).map_err(|_| "Invalid transition head size")?;
            if size > MAX_ROW || size > self.remaining {
                return Err("Transition head exceeds the scan budget".into());
            }
            let workspace: String = row.get(1).map_err(|_| "Invalid transition workspace")?;
            let id: String = row
                .get(2)
                .map_err(|_| "Invalid transition project identity")?;
            let revision: u64 = row.get(3).map_err(|_| "Invalid transition head revision")?;
            label(&workspace, 120)?;
            label(&id, 120)?;
            if revision == 0 || revision > 9_007_199_254_740_991 {
                return Err("Invalid transition head revision".into());
            }
            self.record(
                &serde_json::to_vec(&(&workspace, &id, revision)).map_err(|e| e.to_string())?,
            )?;
            if heads.insert((workspace, id), revision).is_some() {
                return Err("Ambiguous transition head identity".into());
            }
        }
        Ok(heads)
    }
    fn transition_bases(&mut self, db: &Connection) -> Result<BTreeMap<BaseKey, Base>, String> {
        self.record(b"workspace_transition_bases")?;
        let size="length(CAST(workspace AS BLOB))+length(CAST(project_id AS BLOB))+length(CAST(hash AS BLOB))+length(CAST(data AS BLOB))";
        let bounded = |name: &str| format!("CASE WHEN {size}<=?1 THEN {name} END");
        let sql = format!(
            "SELECT {size},{},{},{},{} FROM workspace_transition_bases ORDER BY rowid LIMIT 1001",
            bounded("workspace"),
            bounded("project_id"),
            bounded("hash"),
            bounded("data")
        );
        let mut statement = db
            .prepare(&sql)
            .map_err(|_| "Transition source schema is unsupported")?;
        let mut rows = statement
            .query([MAX_ROW])
            .map_err(|_| "Transition source snapshots are unavailable")?;
        let mut bases = BTreeMap::new();
        while let Some(row) = rows
            .next()
            .map_err(|_| "Transition source snapshot is unavailable")?
        {
            self.entry()?;
            let size: usize = row.get(0).map_err(|_| "Invalid transition source size")?;
            if size > MAX_ROW || size > self.remaining {
                return Err("Transition source exceeds the scan budget".into());
            }
            let workspace: String = row.get(1).map_err(|_| "Invalid transition workspace")?;
            let id: String = row
                .get(2)
                .map_err(|_| "Invalid transition project identity")?;
            let hash: String = row.get(3).map_err(|_| "Invalid transition source hash")?;
            let data: String = row
                .get(4)
                .map_err(|_| "Invalid transition source document")?;
            label(&workspace, 120)?;
            label(&id, 120)?;
            self.record(
                &serde_json::to_vec(&(&workspace, &id, &hash, &data)).map_err(|e| e.to_string())?,
            )?;
            if format!("{:x}", Sha256::digest(data.as_bytes())) != hash {
                return Err(
                    "Transition source integrity check failed; preserve the database".into(),
                );
            }
            let project = crate::video_sequence::parse(data.as_bytes())
                .map_err(|_| "Unsupported or damaged transition source document")?;
            label(&project.title, 1024)?;
            if project.id != id {
                return Err("Transition source identity differs from its document".into());
            }
            let mut matches = vec![];
            for selected in 0..self.content.len() {
                (self.check)()?;
                if self.content[selected].as_ref().is_some_and(|current| {
                    project.assets.iter().any(|asset| {
                        asset.bytes == current.bytes
                            && asset.sha256.eq_ignore_ascii_case(&current.sha256)
                    }) || project.audio_sources.iter().any(|asset| {
                        asset.bytes == current.bytes
                            && asset.sha256.eq_ignore_ascii_case(&current.sha256)
                    })
                }) {
                    matches.push(selected);
                }
            }
            for selected in &matches {
                self.transition_candidate(
                    *selected,
                    "transition_base",
                    (&workspace, &id, &hash),
                    &project.title,
                    None,
                )?;
            }
            if bases
                .insert((workspace, id, hash), Base { project, matches })
                .is_some()
            {
                return Err("Ambiguous transition source identity".into());
            }
        }
        Ok(bases)
    }
    fn transition_revisions(
        &mut self,
        db: &Connection,
        heads: &BTreeMap<(String, String), u64>,
        bases: &BTreeMap<BaseKey, Base>,
    ) -> Result<(), String> {
        self.record(b"workspace_transition_revisions")?;
        let size="length(CAST(workspace AS BLOB))+length(CAST(project_id AS BLOB))+length(CAST(data AS BLOB))";
        let bounded = |name: &str| format!("CASE WHEN {size}<=?1 THEN {name} END");
        let sql=format!("SELECT {size},{},{},revision,{} FROM workspace_transition_revisions ORDER BY rowid LIMIT 1001",bounded("workspace"),bounded("project_id"),bounded("data"));
        let mut statement = db
            .prepare(&sql)
            .map_err(|_| "Transition revision schema is unsupported")?;
        let mut rows = statement
            .query([MAX_ROW])
            .map_err(|_| "Transition revisions are unavailable")?;
        let mut seen = HashSet::new();
        let mut found_heads = HashSet::new();
        while let Some(row) = rows
            .next()
            .map_err(|_| "Transition revision is unavailable")?
        {
            self.entry()?;
            let size: usize = row.get(0).map_err(|_| "Invalid transition revision size")?;
            if size > MAX_ROW || size > self.remaining {
                return Err("Transition revision exceeds the scan budget".into());
            }
            let workspace: String = row.get(1).map_err(|_| "Invalid transition workspace")?;
            let id: String = row
                .get(2)
                .map_err(|_| "Invalid transition project identity")?;
            let revision: u64 = row
                .get(3)
                .map_err(|_| "Invalid transition revision identity")?;
            let data: String = row.get(4).map_err(|_| "Invalid transition revision data")?;
            label(&workspace, 120)?;
            label(&id, 120)?;
            self.record(
                &serde_json::to_vec(&(&workspace, &id, revision, &data))
                    .map_err(|e| e.to_string())?,
            )?;
            let record = store::decode_record(&data, &workspace, &id, revision)?;
            let base = bases
                .get(&(workspace.clone(), id.clone(), record.project.hash.clone()))
                .ok_or(
                    "Transition revision has no verified immutable source; preserve the database",
                )?;
            store::proposal_timing(&base.project, &record.edges)?;
            let identity = (workspace.clone(), id.clone());
            let head = heads.get(&identity);
            let active = head == Some(&revision);
            if active {
                found_heads.insert(identity.clone());
            }
            if head.is_none() {
                self.note("Some transition revisions have no current-draft pointer; current status is unresolved");
            }
            if !seen.insert((identity, revision)) {
                return Err("Ambiguous transition revision identity".into());
            }
            for selected in &base.matches {
                self.transition_candidate(
                    *selected,
                    if active {
                        "transition_draft"
                    } else {
                        "transition_revision"
                    },
                    (&workspace, &id, &record.project.hash),
                    &base.project.title,
                    Some(revision),
                )?;
            }
        }
        if heads.keys().any(|key| !found_heads.contains(key)) {
            return Err(
                "A current transition draft points to a missing revision; preserve the database"
                    .into(),
            );
        }
        Ok(())
    }
    fn transition_candidate(
        &mut self,
        selected: usize,
        kind: &'static str,
        identity: (&str, &str, &str),
        name: &str,
        revision: Option<u64>,
    ) -> Result<(), String> {
        let (workspace, id, hash) = identity;
        self.add(
            selected,
            Reference {
                kind,
                workspace_id: Some(workspace.into()),
                workspace_name: self
                    .names
                    .get(workspace)
                    .filter(|name| !name.is_empty())
                    .cloned(),
                name: name.into(),
                id: id.into(),
                revision,
                history_id: None,
                source_snapshot: Some(hash.into()),
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::params;
    const ROOT: &str = "C:\\Library";
    const HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";
    fn settings() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE user_data(key TEXT PRIMARY KEY,value TEXT);")
            .unwrap();
        db.execute(
            "INSERT INTO user_data VALUES('openphoto.workspaces',?1)",
            [serde_json::json!([{"id":"one","name":"Current library","root":ROOT}]).to_string()],
        )
        .unwrap();
        db
    }
    fn selected() -> Vec<Selection> {
        serde_json::from_value(serde_json::json!([{"root":ROOT,"path":format!("{ROOT}\\renamed.jpg"),"expected_source_version":"renderer-value"}])).unwrap()
    }
    fn db() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        store::initialize_inventory_fixture(&db).unwrap();
        db
    }
    fn document() -> String {
        serde_json::json!({"schema_version":3,"id":"project","title":"Retained transition source","assets":[{"id":"asset","relative_path":"old-name.jpg","sha256":HASH,"bytes":7,"media":{"kind":"photo","width":96,"height":64}}],"clips":[],"output":{"width":1920,"height":1080,"fit":"fit"},"frame_rate":30}).to_string()
    }
    fn base(db: &Connection) -> String {
        let raw = document();
        let hash = format!("{:x}", Sha256::digest(raw.as_bytes()));
        db.execute(
            "INSERT INTO workspace_transition_bases VALUES('removed-workspace','project',?1,?2)",
            params![hash, raw],
        )
        .unwrap();
        hash
    }
    fn revision(db: &Connection, hash: &str, n: u64) {
        let record = store::TransitionRecord {
            schema_version: 1,
            timing_policy: 1,
            workspace: "removed-workspace".into(),
            project_id: "project".into(),
            revision: n,
            project: store::ProjectReceipt {
                revision: 2,
                hash: hash.into(),
            },
            edges: vec![],
            recovered_from: None,
        };
        db.execute("INSERT INTO workspace_transition_revisions VALUES('removed-workspace','project',?1,?2)",params![n,serde_json::to_string(&record).unwrap()]).unwrap();
    }
    fn content() -> Vec<Option<ContentIdentity>> {
        vec![Some(ContentIdentity {
            spellings: vec![],
            recorded_xmp_identity: None,
            recorded_root_identity: None,
            bytes: 7,
            sha256: HASH.into(),
        })]
    }
    #[test]
    fn verified_content_matches_base_current_and_saved_revision_without_folder_inference() {
        let settings = settings();
        let db = db();
        let hash = base(&db);
        revision(&db, &hash, 1);
        revision(&db, &hash, 2);
        db.execute(
            "INSERT INTO workspace_transition_heads VALUES('removed-workspace','project',2)",
            [],
        )
        .unwrap();
        let changes = (settings.total_changes(), db.total_changes());
        let (impact, stamp) =
            scan_with_content(&settings, Some(&db), &selected(), &content(), &|| Ok(())).unwrap();
        assert!(!impact.complete);
        let refs = &impact.items[0].references;
        for kind in ["transition_base", "transition_draft", "transition_revision"] {
            assert!(refs.iter().any(|r| r.kind == kind
                && r.workspace_id.as_deref() == Some("removed-workspace")
                && r.workspace_name.is_none()
                && r.source_snapshot.as_deref() == Some(hash.as_str())));
        }
        assert!(impact
            .limitations
            .iter()
            .any(|note| note.contains("original folders")));
        assert_eq!(changes, (settings.total_changes(), db.total_changes()));
        assert_eq!(
            stamp,
            scan_with_content(&settings, Some(&db), &selected(), &content(), &|| Ok(()))
                .unwrap()
                .1
        );
    }
    #[test]
    fn unverified_changed_or_wrong_content_cannot_create_transition_candidates() {
        let settings = settings();
        let db = db();
        base(&db);
        for identity in [
            None,
            Some(ContentIdentity {
                spellings: vec![],
                recorded_xmp_identity: None,
                recorded_root_identity: None,
                bytes: 8,
                sha256: HASH.into(),
            }),
            Some(ContentIdentity {
                spellings: vec![],
                recorded_xmp_identity: None,
                recorded_root_identity: None,
                bytes: 7,
                sha256: "1".repeat(64),
            }),
        ] {
            let (impact, _) =
                scan_with_content(&settings, Some(&db), &selected(), &[identity], &|| Ok(()))
                    .unwrap();
            assert!(impact.items[0]
                .references
                .iter()
                .all(|r| !r.kind.starts_with("transition_")));
        }
        assert!(scan_with_content(&settings, Some(&db), &selected(), &[], &|| Ok(())).is_err());
    }
    #[test]
    fn same_content_copies_are_explicit_candidates_and_missing_heads_are_not_current() {
        let settings = settings();
        let db = db();
        let hash = base(&db);
        revision(&db, &hash, 1);
        let mut selection = selected();
        let mut second = selected().remove(0);
        second.path = format!("{ROOT}\\another-copy.jpg");
        selection.push(second);
        let (impact, _) = scan_with_content(
            &settings,
            Some(&db),
            &selection,
            &[content()[0].clone(), content()[0].clone()],
            &|| Ok(()),
        )
        .unwrap();
        assert!(impact.items.iter().all(|item| item
            .references
            .iter()
            .any(|r| r.kind == "transition_revision")));
        assert!(impact
            .items
            .iter()
            .all(|item| item.references.iter().all(|r| r.kind != "transition_draft")));
        assert!(impact
            .limitations
            .iter()
            .any(|note| note.contains("current status is unresolved")));
    }
    #[test]
    fn partial_schema_tampered_bases_and_missing_source_records_fail_closed() {
        let settings = settings();
        let broken = Connection::open_in_memory().unwrap();
        broken.execute_batch("CREATE TABLE workspace_transition_heads(workspace TEXT,project_id TEXT,revision INTEGER);").unwrap();
        assert!(scan_with_content(
            &settings,
            Some(&broken),
            &selected(),
            &content(),
            &|| Ok(())
        )
        .is_err());
        let db = db();
        let hash = base(&db);
        db.execute_batch("DROP TRIGGER workspace_transition_base_no_update;")
            .unwrap();
        db.execute("UPDATE workspace_transition_bases SET data='{}'", [])
            .unwrap();
        db.execute_batch("CREATE TRIGGER workspace_transition_base_no_update BEFORE UPDATE ON workspace_transition_bases BEGIN SELECT RAISE(ABORT,'Transition bases are immutable'); END").unwrap();
        assert!(
            scan_with_content(&settings, Some(&db), &selected(), &content(), &|| Ok(()))
                .unwrap_err()
                .contains("integrity")
        );
        let missing = super::tests::db();
        revision(&missing, &hash, 1);
        assert!(
            scan_with_content(&settings, Some(&missing), &selected(), &content(), &|| Ok(
                ()
            ))
            .unwrap_err()
            .contains("no verified immutable source")
        );
    }
    #[test]
    fn dangling_heads_and_invalid_records_are_rejected_without_updates() {
        let settings = settings();
        let db = db();
        let hash = base(&db);
        revision(&db, &hash, 1);
        db.execute(
            "INSERT INTO workspace_transition_heads VALUES('removed-workspace','project',2)",
            [],
        )
        .unwrap();
        assert!(
            scan_with_content(&settings, Some(&db), &selected(), &content(), &|| Ok(()))
                .unwrap_err()
                .contains("missing revision")
        );
        db.execute("UPDATE workspace_transition_heads SET revision=1", [])
            .unwrap();
        db.execute_batch("DROP TRIGGER workspace_transition_no_update;")
            .unwrap();
        db.execute("UPDATE workspace_transition_revisions SET data='{}'", [])
            .unwrap();
        db.execute_batch("CREATE TRIGGER workspace_transition_no_update BEFORE UPDATE ON workspace_transition_revisions BEGIN SELECT RAISE(ABORT,'Transition history is immutable'); END").unwrap();
        assert!(
            scan_with_content(&settings, Some(&db), &selected(), &content(), &|| Ok(())).is_err()
        );
    }
    #[test]
    fn head_changes_and_nonmatching_content_change_the_inventory_stamp() {
        let settings = settings();
        let db = db();
        let hash = base(&db);
        revision(&db, &hash, 1);
        revision(&db, &hash, 2);
        db.execute(
            "INSERT INTO workspace_transition_heads VALUES('removed-workspace','project',1)",
            [],
        )
        .unwrap();
        let before = scan_with_content(&settings, Some(&db), &selected(), &[None], &|| Ok(()))
            .unwrap()
            .1;
        db.execute("UPDATE workspace_transition_heads SET revision=2", [])
            .unwrap();
        assert_ne!(
            before,
            scan_with_content(&settings, Some(&db), &selected(), &[None], &|| Ok(()))
                .unwrap()
                .1
        );
    }
    #[test]
    fn fingerprint_parser_refuses_unsupported_or_malformed_versions() {
        assert!(ContentIdentity::verified_version(&format!("source-v1:7:1:2:{HASH}")).is_some());
        for value in [
            "source-v2:7:1:2:hash".into(),
            format!("source-v1:7:1:1000000000:{HASH}"),
            format!("source-v1:7:1:2:{HASH}:extra"),
            "source-v1:7:1:2:bad".into(),
        ] {
            assert!(ContentIdentity::verified_version(&value).is_none());
        }
    }
    #[test]
    fn invalid_edges_use_the_existing_native_timing_validator() {
        let settings = settings();
        let db = db();
        let hash = base(&db);
        let record = store::TransitionRecord {
            schema_version: 1,
            timing_policy: 1,
            workspace: "removed-workspace".into(),
            project_id: "project".into(),
            revision: 1,
            project: store::ProjectReceipt { revision: 2, hash },
            edges: vec![store::Edge {
                from_clip_id: "from".into(),
                to_clip_id: "to".into(),
                frames: 3,
            }],
            recovered_from: None,
        };
        db.execute(
            "INSERT INTO workspace_transition_revisions VALUES('removed-workspace','project',1,?1)",
            [serde_json::to_string(&record).unwrap()],
        )
        .unwrap();
        assert!(
            scan_with_content(&settings, Some(&db), &selected(), &content(), &|| Ok(())).is_err()
        );
    }
    #[test]
    fn transition_rows_share_existing_record_and_size_budgets() {
        let settings = settings();
        let db = db();
        for i in 0..1001 {
            db.execute(
                "INSERT INTO workspace_transition_heads VALUES('removed-workspace',?1,1)",
                [format!("project-{i}")],
            )
            .unwrap();
        }
        assert!(
            scan_with_content(&settings, Some(&db), &selected(), &content(), &|| Ok(()))
                .unwrap_err()
                .contains("1000")
        );
        let large = super::tests::db();
        large
            .execute(
                "INSERT INTO workspace_transition_bases VALUES('one','project',?1,?2)",
                params![HASH, " ".repeat(MAX_ROW + 1)],
            )
            .unwrap();
        assert!(
            scan_with_content(&settings, Some(&large), &selected(), &content(), &|| Ok(()))
                .unwrap_err()
                .contains("budget")
        );
    }
    #[test]
    fn cancellation_during_transition_scanning_never_returns_partial_matches() {
        let settings = settings();
        let db = db();
        let hash = base(&db);
        for n in 1..50 {
            revision(&db, &hash, n);
        }
        let changes = db.total_changes();
        let calls = std::cell::Cell::new(0);
        assert_eq!(
            scan_with_content(&settings, Some(&db), &selected(), &content(), &|| {
                calls.set(calls.get() + 1);
                if calls.get() > 70 {
                    Err("cancelled".into())
                } else {
                    Ok(())
                }
            })
            .unwrap_err(),
            "cancelled"
        );
        assert_eq!(db.total_changes(), changes);
    }
}
