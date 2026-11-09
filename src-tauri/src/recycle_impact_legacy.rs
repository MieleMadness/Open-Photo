//! Older folder-owned projects and organizational recovery snapshots, read-only.
use super::*;

impl Scan<'_> {
    fn table_present(&mut self, db: &Connection, name: &str) -> Result<bool, String> {
        (self.check)()?;
        self.record(name.as_bytes())?;
        let exists: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?1)",
                [name],
                |r| r.get(0),
            )
            .map_err(|_| "Saved reference schema is unavailable")?;
        self.record(if exists { b"present" } else { b"absent" })?;
        if !exists {
            self.note(&format!(
                "{name} is unavailable; that saved-reference format was not checked"
            ));
        }
        Ok(exists)
    }
    fn note(&mut self, note: &str) {
        if !self.report.limitations.iter().any(|value| value == note) {
            self.report.limitations.push(note.into());
        }
    }
    fn entry(&mut self) -> Result<(), String> {
        (self.check)()?;
        self.documents += 1;
        if self.documents > MAX_DOCUMENTS {
            return Err("Saved reference inventory exceeds 1000 saved records".into());
        }
        Ok(())
    }
    pub(super) fn settings_history(&mut self, db: &Connection) -> Result<(), String> {
        if !self.table_present(db, "user_data_history")? {
            return Ok(());
        }
        let mut statement=db.prepare("SELECT id,key,length(CAST(value AS BLOB)),CASE WHEN length(CAST(value AS BLOB))<=?1 THEN value END FROM user_data_history WHERE key IN ('openphoto.workspaces','openphoto.collections') ORDER BY id LIMIT 1001").map_err(|_|"Settings recovery schema is unsupported")?;
        let mut rows = statement
            .query([MAX_ROW])
            .map_err(|_| "Settings recovery snapshot is unavailable")?;
        while let Some(row) = rows
            .next()
            .map_err(|_| "Settings recovery row is unavailable")?
        {
            self.entry()?;
            let id: i64 = row
                .get(0)
                .map_err(|_| "Invalid settings recovery identity")?;
            let key: String = row.get(1).map_err(|_| "Invalid settings recovery kind")?;
            let size: usize = row.get(2).map_err(|_| "Invalid settings recovery size")?;
            if id <= 0 || id > 9_007_199_254_740_991 || size > MAX_ROW || size > self.remaining {
                return Err("Settings recovery identity or scan budget is invalid".into());
            }
            let raw: String = row
                .get(3)
                .map_err(|_| "Settings recovery data exceeds the scan budget")?;
            self.record(&serde_json::to_vec(&(id, &key, &raw)).map_err(|e| e.to_string())?)?;
            match key.as_str() {
                "openphoto.workspaces" => self.workspace_value(&raw, Some(id))?,
                "openphoto.collections" => self.collection_value(&raw, Some(id))?,
                _ => return Err("Unsupported settings recovery kind".into()),
            }
        }
        Ok(())
    }
    pub(super) fn legacy_projects(&mut self, db: &Connection) -> Result<(), String> {
        for (table, history_table, current_kind, history_kind) in [
            (
                "projects",
                "project_history",
                "legacy_project",
                "legacy_project_history",
            ),
            (
                "video_sequences",
                "video_sequence_history",
                "legacy_sequence",
                "legacy_sequence_history",
            ),
        ] {
            let parent_exists = self.table_present(db, table)?;
            if parent_exists {
                let size="length(CAST(id AS BLOB))+length(CAST(root AS BLOB))+length(CAST(data AS BLOB))";
                let bounded = |column: &str| format!("CASE WHEN {size}<=?1 THEN {column} END");
                let sql = format!(
                    "SELECT {size},{},{},revision,NULL,{} FROM {table} ORDER BY rowid LIMIT 1001",
                    bounded("id"),
                    bounded("root"),
                    bounded("data")
                );
                self.legacy_rows(db, &sql, current_kind)?;
            }
            if !self.table_present(db, history_table)? {
                continue;
            }
            let mut columns = db
                .prepare(&format!("PRAGMA table_info({history_table})"))
                .map_err(|_| "Legacy recovery schema is unsupported")?;
            let columns = columns
                .query_map([], |r| r.get::<_, String>(1))
                .map_err(|_| "Legacy recovery schema is unavailable")?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| "Invalid legacy recovery schema")?;
            let revision = if columns.iter().any(|column| column == "revision") {
                "h.revision"
            } else {
                "NULL"
            };
            let root = if parent_exists { "p.root" } else { "NULL" };
            let join = if parent_exists {
                format!("LEFT JOIN {table} p ON p.id=h.project_id")
            } else {
                String::new()
            };
            let size=format!("length(CAST(h.project_id AS BLOB))+coalesce(length(CAST({root} AS BLOB)),0)+length(CAST(h.data AS BLOB))");
            let bounded = |column: &str| format!("CASE WHEN {size}<=?1 THEN {column} END");
            let sql=format!("SELECT {size},{},{},{revision},h.id,{} FROM {history_table} h {join} ORDER BY h.id LIMIT 1001",bounded("h.project_id"),bounded(root),bounded("h.data"));
            self.legacy_rows(db, &sql, history_kind)?;
            self.note("Legacy earlier-save paths use the parent's currently saved folder; original historical locations are not recorded or proven");
        }
        Ok(())
    }
    fn legacy_rows(
        &mut self,
        db: &Connection,
        sql: &str,
        kind: &'static str,
    ) -> Result<(), String> {
        let mut statement = db
            .prepare(sql)
            .map_err(|_| "Legacy project/reference schema is unsupported")?;
        let mut rows = statement
            .query([MAX_ROW])
            .map_err(|_| "Legacy project references are unavailable")?;
        let mut identities = HashSet::new();
        while let Some(row) = rows
            .next()
            .map_err(|_| "Legacy project reference row is unavailable")?
        {
            self.entry()?;
            let size: usize = row.get(0).map_err(|_| "Invalid legacy reference size")?;
            if size > MAX_ROW || size > self.remaining {
                return Err("Legacy project reference exceeds the scan budget".into());
            }
            let id: String = row.get(1).map_err(|_| "Invalid legacy project identity")?;
            let root: Option<String> = row.get(2).map_err(|_| "Invalid legacy source folder")?;
            let revision: Option<u64> =
                row.get(3).map_err(|_| "Invalid legacy project revision")?;
            let history_id: Option<i64> =
                row.get(4).map_err(|_| "Invalid legacy recovery identity")?;
            let data: String = row.get(5).map_err(|_| "Invalid legacy project document")?;
            label(&id, 120)?;
            if revision.is_some_and(|n| n == 0 || n > 9_007_199_254_740_991)
                || history_id.is_some_and(|n| n <= 0 || n > 9_007_199_254_740_991)
                || (!kind.ends_with("history") && (revision.is_none() || root.is_none()))
            {
                return Err("Invalid legacy reference ownership or revision".into());
            }
            if !identities.insert((id.clone(), history_id)) {
                return Err("Legacy reference identities or parent bindings are ambiguous".into());
            }
            self.record(
                &serde_json::to_vec(&(&id, &root, revision, history_id, &data))
                    .map_err(|e| e.to_string())?,
            )?;
            #[derive(Deserialize)]
            struct Format {
                schema_version: u32,
            }
            let version = serde_json::from_str::<Format>(&data)
                .map_err(|_| "Legacy project data needs repair")?
                .schema_version;
            if (kind.starts_with("legacy_project") && version != 1)
                || (kind.starts_with("legacy_sequence") && !matches!(version, 2 | 3))
            {
                return Err("Unsupported legacy project document version".into());
            }
            let project = crate::video_sequence::parse(data.as_bytes()).map_err(|_| {
                "A legacy project/recovery document cannot be inventoried; preserve it for review"
            })?;
            label(&project.title, 1024)?;
            if project.id != id {
                return Err("Legacy project identity does not match its document".into());
            }
            let Some(root) = root else {
                self.note("Orphan legacy recovery documents have no saved parent folder; their source locations are unresolved");
                continue;
            };
            key(&root)?;
            let mut matched = HashSet::new();
            for path in project
                .assets
                .iter()
                .map(|asset| &asset.relative_path)
                .chain(
                    project
                        .audio_sources
                        .iter()
                        .map(|asset| &asset.relative_path),
                )
            {
                (self.check)()?;
                if path.len() > 4096
                    || path.contains([':', '\0'])
                    || std::path::Path::new(path).is_absolute()
                    || path
                        .replace('\\', "/")
                        .split('/')
                        .any(|part| part.is_empty() || matches!(part, "." | ".."))
                {
                    return Err("Ambiguous legacy source path".into());
                }
                let candidate = key(&format!("{root}/{path}"))?;
                for selected in 0..self.keys.len() {
                    if candidate == self.keys[selected] && matched.insert(selected) {
                        self.add(
                            selected,
                            Reference {
                                kind,
                                workspace_id: None,
                                workspace_name: None,
                                name: project.title.clone(),
                                id: id.clone(),
                                revision,
                                history_id,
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
    use super::*;
    use rusqlite::params;
    const ROOT: &str = "C:\\Legacy";
    fn selected() -> Vec<Selection> {
        serde_json::from_value(serde_json::json!([{"root":ROOT,"path":format!("{ROOT}\\one.mp4"),"expected_source_version":"saved"}])).unwrap()
    }
    fn settings() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE user_data(key TEXT PRIMARY KEY,value TEXT);CREATE TABLE user_data_history(id INTEGER PRIMARY KEY,key TEXT,value TEXT);").unwrap();
        db.execute(
            "INSERT INTO user_data VALUES('openphoto.workspaces',?1)",
            [
                serde_json::json!([{"id":"active","name":"Current workspace","roots":[ROOT]}])
                    .to_string(),
            ],
        )
        .unwrap();
        db
    }
    fn projects(old_history: bool) -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE projects(id TEXT PRIMARY KEY,root TEXT,title TEXT,revision INTEGER,data TEXT,updated INTEGER);CREATE TABLE video_sequences(id TEXT PRIMARY KEY,root TEXT,title TEXT,revision INTEGER,data TEXT,updated INTEGER);CREATE TABLE video_sequence_history(id INTEGER PRIMARY KEY,project_id TEXT,revision INTEGER,data TEXT);").unwrap();
        db.execute_batch(if old_history{"CREATE TABLE project_history(id INTEGER PRIMARY KEY,project_id TEXT,data TEXT);"}else{"CREATE TABLE project_history(id INTEGER PRIMARY KEY,project_id TEXT,revision INTEGER,data TEXT);"}).unwrap();
        db
    }
    fn single() -> crate::video_project::Project {
        use crate::video_project::*;
        let info=crate::video_probe::parse_probe(br#"{"streams":[{"index":0,"codec_type":"video","codec_name":"h264","width":96,"height":64,"time_base":"1/90000"}],"format":{"duration":"2"}}"#).unwrap();
        Project {
            schema_version: 1,
            id: "legacy".into(),
            title: "Legacy edit".into(),
            asset: Asset {
                id: "asset".into(),
                relative_path: "one.mp4".into(),
                sha256: "0".repeat(64),
                bytes: 7,
                info,
            },
            clips: vec![Clip {
                id: "clip".into(),
                asset_id: "asset".into(),
                source_in: VideoTime::from_seconds(0.0, "1/90000").unwrap(),
                source_out: VideoTime::from_seconds(2.0, "1/90000").unwrap(),
                edits: Edits::default(),
            }],
            output: Output {
                width: 1920,
                height: 1080,
                fit: "fit".into(),
            },
        }
    }
    fn insert_single(db: &Connection) {
        db.execute(
            "INSERT INTO projects VALUES('legacy',?1,'Legacy edit',3,?2,0)",
            params![ROOT, serde_json::to_string(&single()).unwrap()],
        )
        .unwrap();
    }
    #[test]
    fn legacy_single_sequence_and_history_candidates_have_no_invented_workspace() {
        let settings = settings();
        let db = projects(false);
        insert_single(&db);
        let raw = serde_json::to_string(&single()).unwrap();
        db.execute("INSERT INTO project_history VALUES(8,'legacy',2,?1)", [raw])
            .unwrap();
        let mut sequence = crate::video_sequence::migrate(single()).unwrap();
        sequence.id = "sequence".into();
        let raw = serde_json::to_string(&sequence).unwrap();
        db.execute(
            "INSERT INTO video_sequences VALUES('sequence',?1,'Sequence',2,?2,0)",
            params![ROOT, raw],
        )
        .unwrap();
        let mut legacy_two = serde_json::to_value(&sequence).unwrap();
        legacy_two["schema_version"] = serde_json::json!(2);
        for asset in legacy_two["assets"].as_array_mut().unwrap() {
            let fields = asset.as_object_mut().unwrap();
            let media = fields.remove("media").unwrap();
            fields.insert("info".into(), media["info"].clone());
        }
        db.execute(
            "INSERT INTO video_sequence_history VALUES(9,'sequence',1,?1)",
            [legacy_two.to_string()],
        )
        .unwrap();
        let changes = (settings.total_changes(), db.total_changes());
        let (impact, _) = scan(&settings, Some(&db), &selected(), &|| Ok(())).unwrap();
        let refs = &impact.items[0].references;
        for kind in [
            "legacy_project",
            "legacy_project_history",
            "legacy_sequence",
            "legacy_sequence_history",
        ] {
            assert!(refs
                .iter()
                .any(|r| r.kind == kind && r.workspace_id.is_none() && r.workspace_name.is_none()));
        }
        assert!(!impact.complete);
        assert_eq!(refs.len(), 5);
        assert!(impact
            .limitations
            .iter()
            .any(|s| s.contains("historical locations")));
        assert_eq!(changes, (settings.total_changes(), db.total_changes()));
    }
    #[test]
    fn older_history_without_revision_is_read_without_migration() {
        let settings = settings();
        let db = projects(true);
        insert_single(&db);
        db.execute(
            "INSERT INTO project_history VALUES(1,'legacy',?1)",
            [serde_json::to_string(&single()).unwrap()],
        )
        .unwrap();
        let (impact, _) = scan(&settings, Some(&db), &selected(), &|| Ok(())).unwrap();
        assert!(impact.items[0]
            .references
            .iter()
            .any(|r| r.kind == "legacy_project_history"
                && r.revision.is_none()
                && r.history_id == Some(1)));
        let mut q = db.prepare("PRAGMA table_info(project_history)").unwrap();
        let columns = q
            .query_map([], |r| r.get::<_, String>(1))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert!(!columns.iter().any(|s| s == "revision"));
    }
    #[test]
    fn orphan_history_is_fingerprinted_but_never_given_a_fabricated_source_folder() {
        let settings = settings();
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE project_history(id INTEGER PRIMARY KEY,project_id TEXT,data TEXT);",
        )
        .unwrap();
        db.execute(
            "INSERT INTO project_history VALUES(1,'legacy',?1)",
            [serde_json::to_string(&single()).unwrap()],
        )
        .unwrap();
        let (impact, before) = scan(&settings, Some(&db), &selected(), &|| Ok(())).unwrap();
        assert_eq!(impact.items[0].references.len(), 1);
        assert!(impact
            .limitations
            .iter()
            .any(|s| s.contains("Orphan legacy")));
        let mut changed = single();
        changed.title = "Changed orphan".into();
        db.execute(
            "UPDATE project_history SET data=?1",
            [serde_json::to_string(&changed).unwrap()],
        )
        .unwrap();
        assert_ne!(
            before,
            scan(&settings, Some(&db), &selected(), &|| Ok(()))
                .unwrap()
                .1
        );
    }
    #[test]
    fn earlier_settings_keep_archived_names_and_do_not_replace_current_workspace_labels() {
        let settings = settings();
        settings
            .execute(
                "INSERT INTO user_data_history VALUES(4,'openphoto.workspaces',?1)",
                [
                    serde_json::json!([{"id":"active","name":"Earlier name","root":ROOT}])
                        .to_string(),
                ],
            )
            .unwrap();
        settings.execute("INSERT INTO user_data_history VALUES(5,'openphoto.collections',?1)",[serde_json::json!({"schemaVersion":1,"value":[{"id":"old-album","workspaceId":"removed","name":"Earlier album","paths":[format!("{ROOT}\\one.mp4")]}]}).to_string()]).unwrap();
        let (impact, _) = scan(&settings, None, &selected(), &|| Ok(())).unwrap();
        let refs = &impact.items[0].references;
        assert!(refs.iter().any(|r| r.kind == "workspace_history"
            && r.name == "Earlier name"
            && r.history_id == Some(4)));
        assert!(refs.iter().any(|r| r.kind == "collection_history"
            && r.workspace_name.is_none()
            && r.history_id == Some(5)));
        assert!(refs
            .iter()
            .any(|r| r.kind == "workspace_folder" && r.name == "Current workspace"));
    }
    #[test]
    fn changed_archives_and_parent_roots_change_the_snapshot_stamp() {
        let settings = settings();
        let db = projects(false);
        insert_single(&db);
        settings
            .execute(
                "INSERT INTO user_data_history VALUES(1,'openphoto.collections','[]')",
                [],
            )
            .unwrap();
        let before = scan(&settings, Some(&db), &selected(), &|| Ok(()))
            .unwrap()
            .1;
        settings.execute("UPDATE user_data_history SET value=?1",[serde_json::json!([{"id":"unused","workspaceId":"active","name":"Unrelated album","paths":[]}]).to_string()]).unwrap();
        let after = scan(&settings, Some(&db), &selected(), &|| Ok(()))
            .unwrap()
            .1;
        assert_ne!(before, after);
        db.execute("UPDATE projects SET root=?1", ["C:/Other"])
            .unwrap();
        assert_ne!(
            after,
            scan(&settings, Some(&db), &selected(), &|| Ok(()))
                .unwrap()
                .1
        );
    }
    #[test]
    fn malformed_archives_future_documents_and_oversized_rows_fail_closed() {
        let settings = settings();
        let db = projects(false);
        insert_single(&db);
        settings
            .execute(
                "INSERT INTO user_data_history VALUES(1,'openphoto.workspaces','{')",
                [],
            )
            .unwrap();
        assert!(scan(&settings, Some(&db), &selected(), &|| Ok(())).is_err());
        settings
            .execute("DELETE FROM user_data_history", [])
            .unwrap();
        let mut future = single();
        future.schema_version = 99;
        db.execute(
            "UPDATE projects SET data=?1",
            [serde_json::to_string(&future).unwrap()],
        )
        .unwrap();
        assert!(scan(&settings, Some(&db), &selected(), &|| Ok(())).is_err());
        db.execute("UPDATE projects SET data=?1", [" ".repeat(MAX_ROW + 1)])
            .unwrap();
        assert!(scan(&settings, Some(&db), &selected(), &|| Ok(()))
            .unwrap_err()
            .contains("budget"));
    }
    #[test]
    fn recovery_collection_paths_share_the_current_settings_budget() {
        let settings = settings();
        let album = |count: usize| {
            serde_json::json!([{"id":"album","workspaceId":"active","name":"Album","paths":vec!["C:/Other/no.mp4";count]}]).to_string()
        };
        settings
            .execute(
                "INSERT INTO user_data VALUES('openphoto.collections',?1)",
                [album(25_000)],
            )
            .unwrap();
        settings
            .execute(
                "INSERT INTO user_data_history VALUES(1,'openphoto.collections',?1)",
                [album(25_001)],
            )
            .unwrap();
        assert!(scan(&settings, None, &selected(), &|| Ok(()))
            .unwrap_err()
            .contains("Too many saved collection paths"));
    }
    #[test]
    fn cancellation_during_archive_scanning_returns_no_partial_inventory() {
        let settings = settings();
        for i in 1..100 {
            settings
                .execute(
                    "INSERT INTO user_data_history VALUES(?1,'openphoto.collections','[]')",
                    [i],
                )
                .unwrap();
        }
        let changes = settings.total_changes();
        let calls = std::cell::Cell::new(0);
        assert_eq!(
            scan(&settings, None, &selected(), &|| {
                calls.set(calls.get() + 1);
                if calls.get() > 60 {
                    Err("cancelled".into())
                } else {
                    Ok(())
                }
            })
            .unwrap_err(),
            "cancelled"
        );
        assert_eq!(changes, settings.total_changes());
    }
}
