#[test]
fn lookup_selects_latest_matching_size_and_workspace_and_tracks_edits() {
    let (root, mut record) = fixture();
    let db = db();
    let original = record.project.assets[0].clone();
    let original_id = record.project.id.clone();
    let find = |workspace| {
        matching_project(&db, workspace, &original)
            .unwrap()
            .unwrap()
    };
    store(&db, "a", &record.project, &record.bindings, None).unwrap();
    record.project.id = video_project::id();
    let newer = record.project.id.clone();
    store(&db, "a", &record.project, &record.bindings, None).unwrap();
    record.project.id = video_project::id();
    store(&db, "b", &record.project, &record.bindings, None).unwrap();
    assert_eq!(find("b").project.id, record.project.id);
    record.project.id = video_project::id();
    record.project.assets[0].bytes += 1;
    store(&db, "a", &record.project, &record.bindings, None).unwrap();
    // Equal update seconds must preserve the old rowid tie-breaker.
    db.execute("UPDATE workspace_video_projects SET updated=7", [])
        .unwrap();
    assert_eq!(find("a").project.id, newer);
    let mut edited = find("a");
    edited.project.assets[0].sha256 = "a".repeat(64);
    store(&db, "a", &edited.project, &edited.bindings, Some(1)).unwrap();
    assert_eq!(find("a").project.id, original_id);
    assert_eq!(
        matching_project(&db, "a", &edited.project.assets[0])
            .unwrap()
            .unwrap()
            .revision,
        2
    );
    assert!(matching_project(&db, "other", &original).unwrap().is_none());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn existing_source_lookup_handles_old_formats_and_keeps_broken_rows() {
    let (root, record) = fixture();
    let db = db();
    let asset = &record.project.assets[0];
    let legacy =
        video_sequence::single(&record.project, asset, record.project.clips[0].clone()).unwrap();
    let mut v2 = serde_json::to_value(&record.project).unwrap();
    v2["schema_version"] = serde_json::json!(2);
    let fields = v2["assets"][0].as_object_mut().unwrap();
    let media = fields.remove("media").unwrap();
    fields.insert("info".into(), media["info"].clone());
    db.execute_batch("DROP INDEX workspace_video_single_source")
        .unwrap();
    for (name, data) in [
        ("v1", serde_json::to_string(&legacy).unwrap()),
        ("v2", v2.to_string()),
        ("broken", "invalid-json".to_string()),
    ] {
        db.execute(
            "INSERT INTO workspace_video_projects VALUES(?1,?2,'legacy',4,?3,'{}',0)",
            params![name, record.project.id, data],
        )
        .unwrap();
    }
    initialize(&db).unwrap();
    initialize(&db).unwrap();
    for name in ["v1", "v2"] {
        let restored = matching_project(&db, name, asset).unwrap().unwrap();
        assert_eq!(restored.revision, 4);
        assert_eq!(restored.project.assets[0].sha256, asset.sha256);
    }
    assert!(matching_project(&db, "broken", asset).unwrap().is_none());
    assert!(read(&db, "broken", &record.project.id).is_err());
    let raw: String = db
        .query_row(
            "SELECT data FROM workspace_video_projects WHERE workspace='broken'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(raw, "invalid-json");
    // A matching candidate with bad bindings must still fail validation.
    db.execute(
        "UPDATE workspace_video_projects SET bindings='invalid' WHERE workspace='v1'",
        [],
    )
    .unwrap();
    assert!(matching_project(&db, "v1", asset).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn migration_filters_completed_rows_by_workspace_and_kind_before_loading_data() {
    let (root, record) = fixture();
    let db = db();
    let roots = vec![root.to_string_lossy().into_owned()];
    let data = serde_json::to_string(&record.project).unwrap();
    // A completed legacy draft may no longer contain readable text.
    db.execute(
        "INSERT INTO projects VALUES('shared',?1,'done',1,x'FF',0)",
        [&roots[0]],
    )
    .unwrap();
    db.execute(
        "INSERT INTO video_sequences VALUES('shared',?1,'pending',1,?2,0)",
        params![roots[0], data],
    )
    .unwrap();
    db.execute_batch("INSERT INTO workspace_video_migrations VALUES('a','single','shared','done'), ('b','sequence','shared','other')").unwrap();
    assert!(migrate_legacy(&db, "a", &roots).unwrap().is_empty());
    let count: i64 = db
        .query_row(
            "SELECT count(*) FROM workspace_video_projects WHERE workspace='a'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
    // The same single draft is still pending in b. Conversion must fail there.
    assert!(migrate_legacy(&db, "b", &roots).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[cfg(windows)]
#[test]
#[ignore = "requires generated motion.mp4 in OPENPHOTO_TEST_VIDEO_DIR"]
fn reopen_large_video_workspace_profile() {
    let root = PathBuf::from(std::env::var_os("OPENPHOTO_TEST_VIDEO_DIR").unwrap());
    let path = root.join("motion.mp4");
    let roots = vec![root.to_string_lossy().into_owned()];
    let engine = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/video-engine");
    let db = db();
    let open = || open_source(&db, &engine, "fixture", &roots, path.to_str().unwrap()).unwrap();
    let (mut saved, _) = open();
    saved.project.clips[0].edits.gain_percent = 75;
    assert_eq!(
        store(&db, "fixture", &saved.project, &saved.bindings, Some(1)).unwrap(),
        2
    );
    let mut draft = saved.project.clone();
    db.execute_batch("BEGIN").unwrap();
    for i in 1..5000 {
        draft.id = video_project::id();
        draft.assets[0].sha256 = format!("{i:064x}");
        store(&db, "fixture", &draft, &saved.bindings, None).unwrap();
    }
    db.execute("INSERT INTO video_sequences SELECT id,?1,title,revision,data,updated FROM workspace_video_projects", [&roots[0]]).unwrap();
    db.execute_batch("INSERT INTO workspace_video_migrations SELECT workspace,'sequence',id,id FROM workspace_video_projects; COMMIT").unwrap();
    for pass in 1..=3 {
        let start = std::time::Instant::now();
        initialize(&db).unwrap();
        assert!(migrate_legacy(&db, "fixture", &roots).unwrap().is_empty());
        let migration = start.elapsed();
        let (resumed, pin) = open();
        assert_eq!(resumed.project, saved.project);
        assert_eq!(resumed.revision, 2);
        assert!(pin.is_some());
        let result = loaded_with_video(&roots, resumed, pin.as_ref());
        assert_eq!(result.sources[0].status, "ready");
        println!(
            "pass={pass} migration={migration:?} ready={:?}",
            start.elapsed()
        );
    }
    let count: i64 = db
        .query_row("SELECT count(*) FROM workspace_video_projects", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(count, 5000);
}

#[test]
#[ignore = "local comparison on 5,000 generated, in-memory projects"]
fn saved_project_lookup_profile() {
    let (root, mut record) = fixture();
    let db = db();
    let target = record.project.assets[0].clone();
    let id = record.project.id.clone();
    db.execute_batch("DROP INDEX workspace_video_single_source; BEGIN")
        .unwrap();
    for i in 0..5000 {
        if i != 0 {
            record.project.id = video_project::id();
            record.project.assets[0].sha256 = format!("{i:064x}");
        }
        store(&db, "fixture", &record.project, &record.bindings, None).unwrap();
    }
    db.execute_batch("COMMIT").unwrap();
    let start = std::time::Instant::now();
    let mut query = db.prepare("SELECT id FROM workspace_video_projects WHERE workspace=?1 ORDER BY updated DESC,rowid DESC").unwrap();
    let rows = query
        .query_map(["fixture"], |r| r.get::<_, String>(0))
        .unwrap();
    let mut examined = 0;
    for row in rows {
        let saved = read(&db, "fixture", &row.unwrap()).unwrap();
        examined += 1;
        if let [asset] = saved.project.assets.as_slice() {
            if asset.sha256 == target.sha256 && asset.bytes == target.bytes {
                assert_eq!(saved.project.id, id);
                break;
            }
        }
    }
    assert_eq!(examined, 5000);
    let scan = start.elapsed();
    let start = std::time::Instant::now();
    initialize(&db).unwrap();
    let build = start.elapsed();
    let start = std::time::Instant::now();
    for _ in 0..100 {
        assert_eq!(
            matching_project(&db, "fixture", &target)
                .unwrap()
                .unwrap()
                .project
                .id,
            id
        );
    }
    println!(
        "scan={scan:?} index_build={build:?} lookup_mean={:?}",
        start.elapsed() / 100
    );
    fs::remove_dir_all(root).unwrap();
}
