// Included inside the disposable-fixture test module; never touches user media.
#[test]
fn project_migration_adapter_is_read_only_private_and_observes_fresh_changes() {
    let f = Fixture::new();
    let path = f.root.join("video-projects.sqlite");
    assert!(readonly(&path).is_err());
    assert!(!path.exists());
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE workspace_video_migrations(workspace TEXT NOT NULL,kind TEXT NOT NULL,legacy_id TEXT NOT NULL,project_id TEXT NOT NULL,PRIMARY KEY(workspace,kind,legacy_id));INSERT INTO workspace_video_migrations VALUES('private-removed-workspace','single','private-old-id','private-copy-id')").unwrap();
    drop(db);
    let original = fs::read(&path).unwrap();
    let held = held_review(&f);
    let selected = std::slice::from_ref(&f.selection);
    let content = held.content(selected).unwrap();
    let scan = |db: &Connection| {
        crate::recycle_impact::scan_with_stores(
            &f.settings,
            crate::recycle_impact::Stores {
                projects: Some(db),
                ..Default::default()
            },
            selected,
            &content,
            &|| Ok(()),
        )
        .unwrap()
    };
    let first = readonly(&path).unwrap();
    let (impact, stamp) = scan(&first);
    let baseline = crate::recycle_impact::scan_with_stores(
        &f.settings,
        Default::default(),
        selected,
        &content,
        &|| Ok(()),
    )
    .unwrap()
    .0;
    let json = serde_json::to_string(&impact).unwrap();
    assert!(json.contains("migration mappings were fingerprinted privately"));
    for private in [
        "private-removed-workspace",
        "private-old-id",
        "private-copy-id",
    ] {
        assert!(!json.contains(private));
    }
    assert_eq!(
        serde_json::to_value(&impact).unwrap()["items"][0]["references"],
        serde_json::to_value(&baseline).unwrap()["items"][0]["references"]
    );
    assert_eq!(first.total_changes(), 0);
    assert_eq!(fs::read(&path).unwrap(), original);
    assert!(first
        .execute("DELETE FROM workspace_video_migrations", [])
        .is_err());
    Connection::open(&path)
        .unwrap()
        .execute(
            "UPDATE workspace_video_migrations SET project_id='private-replacement-id'",
            [],
        )
        .unwrap();
    let fresh = readonly(&path).unwrap();
    assert_ne!(stamp, scan(&fresh).1);
    assert_eq!(fresh.total_changes(), 0);
    held.recheck(selected, &|| Ok(())).unwrap();
    assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
}
#[cfg(windows)]
#[test]
fn waveform_cache_observation_is_required_before_appending_a_review_limit() {
    let f = Fixture::new();
    let selected = std::slice::from_ref(&f.selection);
    let root = f.root.join("audio-waveforms-v1");
    let mut held = held_review(&f);
    let waveform = crate::waveform_cache::observation::observe(&root, &|| Ok(())).unwrap();
    let count = held.report.limitations.len();
    fs::create_dir(&root).unwrap();
    fs::write(root.join("lease"), b"").unwrap();
    assert!(held
        .recheck_with_waveform(selected, &waveform, &|| Ok(()))
        .is_err());
    assert_eq!(held.report.limitations.len(), count);
    drop(waveform);
    let waveform = crate::waveform_cache::observation::observe(&root, &|| Ok(())).unwrap();
    held.recheck_with_waveform(selected, &waveform, &|| Ok(()))
        .unwrap();
    let json = serde_json::to_string(&held.report).unwrap();
    assert!(json.contains("opaque keys do not establish"));
    assert!(!json.contains("audio-waveforms-v1"));
    assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
}
#[cfg(windows)]
#[test]
fn stable_waveform_cache_does_not_bypass_source_continuity_or_cancellation() {
    let f = Fixture::new();
    let selected = std::slice::from_ref(&f.selection);
    let waveform =
        crate::waveform_cache::observation::observe(&f.root.join("audio-waveforms-v1"), &|| Ok(()))
            .unwrap();
    let mut held = held_review(&f);
    let count = held.report.limitations.len();
    assert!(held
        .recheck_with_waveform(selected, &waveform, &|| Err("cancelled".into()))
        .is_err());
    assert_eq!(held.report.limitations.len(), count);
    fs::hard_link(&f.selection.path, f.root.join("later-alias.jpg")).unwrap();
    assert!(held
        .recheck_with_waveform(selected, &waveform, &|| Ok(()))
        .is_err());
    assert_eq!(held.report.limitations.len(), count);
    assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
}
#[test]
fn people_cache_adapter_is_read_only_private_and_observes_renames_and_link_changes() {
    let f = Fixture::new();
    let path = f.root.join("ai-faces.sqlite");
    assert!(readonly(&path).is_err());
    assert!(!path.exists());
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE people(id TEXT PRIMARY KEY,name TEXT);CREATE TABLE person_faces(face_key TEXT PRIMARY KEY,person_id TEXT);CREATE TABLE face_index_state(root TEXT,path TEXT,modified_unix INTEGER,detector_key TEXT,embedder_key TEXT,faces INTEGER);CREATE TABLE face_embeddings(root TEXT,path TEXT,face_index INTEGER,modified_unix INTEGER,detector_key TEXT,embedder_key TEXT,x REAL,y REAL,width REAL,height REAL,score REAL,landmarks BLOB,dimensions INTEGER,vector BLOB)").unwrap();
    crate::source_version::initialize(&db).unwrap();
    db.execute(
        "INSERT INTO face_index_state VALUES(?1,?2,1,'private-detector','private-embedder',1)",
        params![f.selection.root, f.selection.path],
    )
    .unwrap();
    db.execute("INSERT INTO face_embeddings VALUES(?1,?2,0,1,'private-detector','private-embedder',1000,2000,320,48,0.9,zeroblob(40),128,zeroblob(512))",params![f.selection.root,f.selection.path]).unwrap();
    db.execute(
        "INSERT INTO people VALUES('private-person','Private Person Name')",
        [],
    )
    .unwrap();
    let key = crate::ai_faces::face_key("private-embedder", &[0; 512]);
    db.execute(
        "INSERT INTO person_faces VALUES(?1,'private-person')",
        [&key],
    )
    .unwrap();
    drop(db);
    let original = fs::read(&path).unwrap();
    let held = held_review(&f);
    let selected = std::slice::from_ref(&f.selection);
    let content = held.content(selected).unwrap();
    let scan = |db: &Connection| {
        crate::recycle_impact::scan_with_stores(
            &f.settings,
            crate::recycle_impact::Stores {
                people_cache: Some(db),
                ..Default::default()
            },
            selected,
            &content,
            &|| Ok(()),
        )
        .unwrap()
    };
    let first = readonly(&path).unwrap();
    let (impact, stamp) = scan(&first);
    let json = serde_json::to_string(&impact).unwrap();
    assert!(json.contains("Saved person assignment for face 1"));
    for private in [
        "private-person",
        "Private Person Name",
        "private-embedder",
        &key,
    ] {
        assert!(!json.contains(private));
    }
    assert_eq!(first.total_changes(), 0);
    assert_eq!(fs::read(&path).unwrap(), original);
    assert!(first.execute("DELETE FROM people", []).is_err());
    Connection::open(&path)
        .unwrap()
        .execute("UPDATE people SET name='Private Renamed Person'", [])
        .unwrap();
    let fresh = readonly(&path).unwrap();
    let renamed = scan(&fresh).1;
    assert_ne!(stamp, renamed);
    assert_eq!(fresh.total_changes(), 0);
    Connection::open(&path)
        .unwrap()
        .execute(
            "UPDATE face_embeddings SET vector=CAST(x'01'||substr(vector,2) AS BLOB)",
            [],
        )
        .unwrap();
    let fresh = readonly(&path).unwrap();
    let (impact, changed) = scan(&fresh);
    assert_ne!(renamed, changed);
    let json = serde_json::to_string(&impact).unwrap();
    assert!(!json.contains("Saved person assignment for face 1"));
    assert!(!json.contains("Private Renamed Person"));
    assert_eq!(fresh.total_changes(), 0);
    held.recheck(selected, &|| Ok(())).unwrap();
    assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
}
#[test]
fn ocr_cache_adapter_is_read_only_private_and_observes_later_payload_changes() {
    let f = Fixture::new();
    let path = f.root.join("ai-ocr.sqlite");
    assert!(readonly(&path).is_err());
    assert!(!path.exists());
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE ocr_index(root TEXT,path TEXT,modified_unix INTEGER,detector_key TEXT,recognizer_key TEXT,text TEXT,regions_json TEXT)").unwrap();
    let regions = |text: &str| {
        serde_json::json!([{"x":1000.0,"y":2000.0,"width":320.0,"height":48.0,"text":text,"confidence":0.9}]).to_string()
    };
    db.execute("INSERT INTO ocr_index VALUES(?1,?2,1,'private-detector','private-recognizer','private words',?3)",params![f.selection.root,f.selection.path,regions("private words")]).unwrap();
    drop(db);
    let original = fs::read(&path).unwrap();
    let held = held_review(&f);
    let selected = std::slice::from_ref(&f.selection);
    let content = held.content(selected).unwrap();
    let scan = |db: &Connection| {
        crate::recycle_impact::scan_with_stores(
            &f.settings,
            crate::recycle_impact::Stores {
                ocr_cache: Some(db),
                ..Default::default()
            },
            selected,
            &content,
            &|| Ok(()),
        )
        .unwrap()
    };
    let first = readonly(&path).unwrap();
    let (impact, stamp) = scan(&first);
    let json = serde_json::to_string(&impact).unwrap();
    assert!(json.contains("Saved text-recognition result"));
    for secret in ["private words", "private-detector", "private-recognizer"] {
        assert!(!json.contains(secret));
    }
    assert_eq!(first.total_changes(), 0);
    assert_eq!(fs::read(&path).unwrap(), original);
    assert!(first.execute("DELETE FROM ocr_index", []).is_err());
    assert_eq!(
        first
            .query_row(
                "SELECT count(*) FROM sqlite_schema WHERE name='ai_source_versions'",
                [],
                |r| r.get::<_, usize>(0)
            )
            .unwrap(),
        0
    );
    Connection::open(&path)
        .unwrap()
        .execute(
            "UPDATE ocr_index SET text='changed private words',regions_json=?1",
            [regions("changed private words")],
        )
        .unwrap();
    let fresh = readonly(&path).unwrap();
    assert_ne!(stamp, scan(&fresh).1);
    assert_eq!(fresh.total_changes(), 0);
    held.recheck(selected, &|| Ok(())).unwrap();
    assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
}
#[test]
fn video_cache_adapter_preserves_existing_staging_and_observes_fresh_payload_changes() {
    let f = Fixture::new();
    let path = f.root.join("ai-embeddings.sqlite");
    let db = Connection::open(&path).unwrap();
    crate::video_semantic::initialize(&db).unwrap();
    db.execute(
        "INSERT INTO video_index_state VALUES(?1,?2,1,18,'fixture')",
        params![f.selection.root, f.selection.path],
    )
    .unwrap();
    db.execute(
        "INSERT INTO video_frames VALUES(?1,?2,1,18,'fixture',1.25,zeroblob(2048))",
        params![f.selection.root, f.selection.path],
    )
    .unwrap();
    db.execute(
        "INSERT INTO video_frame_work VALUES(?1,?2,1,18,'fixture',0,1.25,-1,0,127,255,NULL)",
        params![f.selection.root, f.selection.path],
    )
    .unwrap();
    drop(db);
    let original = fs::read(&path).unwrap();
    let held = held_review(&f);
    let selected = std::slice::from_ref(&f.selection);
    let content = held.content(selected).unwrap();
    let scan = |db: &Connection| {
        crate::recycle_impact::scan_with_stores(
            &f.settings,
            crate::recycle_impact::Stores {
                image_cache: Some(db),
                ..Default::default()
            },
            selected,
            &content,
            &|| Ok(()),
        )
        .unwrap()
    };
    let first = readonly(&path).unwrap();
    let (impact, stamp) = scan(&first);
    assert_eq!(
        serde_json::to_value(impact).unwrap()["items"][0]["references"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["kind"] == "ai_cache")
            .count(),
        3
    );
    assert_eq!(first.total_changes(), 0);
    assert_eq!(fs::read(&path).unwrap(), original);
    assert!(first.execute("DELETE FROM video_frame_work", []).is_err());
    Connection::open(&path)
        .unwrap()
        .execute("UPDATE video_frame_work SET vector=zeroblob(2048)", [])
        .unwrap();
    let fresh = readonly(&path).unwrap();
    assert_ne!(stamp, scan(&fresh).1);
    assert_eq!(fresh.total_changes(), 0);
    assert_eq!(
        fresh
            .query_row("SELECT count(*) FROM video_frame_work", [], |r| r
                .get::<_, usize>(0))
            .unwrap(),
        1
    );
    held.recheck(selected, &|| Ok(())).unwrap();
    assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
}
#[test]
fn image_cache_adapter_is_read_only_without_creation_migration_or_stale_payload_acceptance() {
    let f = Fixture::new();
    let path = f.root.join("ai-embeddings.sqlite");
    assert!(readonly(&path).is_err());
    assert!(!path.exists());
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE semantic_embeddings(root TEXT,path TEXT,modified_unix INTEGER,model_sha256 TEXT,dimensions INTEGER,vector BLOB)").unwrap();
    db.execute(
        "INSERT INTO semantic_embeddings VALUES(?1,?2,1,'fixture',512,zeroblob(2048))",
        params![f.selection.root, f.selection.path],
    )
    .unwrap();
    drop(db);
    let original = fs::read(&path).unwrap();
    let first = readonly(&path).unwrap();
    let held = held_review(&f);
    let selected = std::slice::from_ref(&f.selection);
    let content = held.content(selected).unwrap();
    let scan = |db: &Connection| {
        crate::recycle_impact::scan_with_stores(
            &f.settings,
            crate::recycle_impact::Stores {
                image_cache: Some(db),
                ..Default::default()
            },
            selected,
            &content,
            &|| Ok(()),
        )
        .unwrap()
    };
    let (impact, stamp) = scan(&first);
    assert!(
        serde_json::to_value(impact).unwrap()["items"][0]["references"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["kind"] == "ai_cache")
    );
    assert_eq!(first.total_changes(), 0);
    assert_eq!(fs::read(&path).unwrap(), original);
    assert!(first
        .execute("DELETE FROM semantic_embeddings", [])
        .is_err());
    assert_eq!(
        first
            .query_row(
                "SELECT count(*) FROM sqlite_schema WHERE name='ai_source_versions'",
                [],
                |r| r.get::<_, usize>(0)
            )
            .unwrap(),
        0
    );
    Connection::open(&path)
        .unwrap()
        .execute(
            "UPDATE semantic_embeddings SET vector=CAST(x'01'||substr(vector,2) AS BLOB)",
            [],
        )
        .unwrap();
    let fresh = readonly(&path).unwrap();
    assert_ne!(stamp, scan(&fresh).1);
    assert_eq!(fresh.total_changes(), 0);
    held.recheck(selected, &|| Ok(())).unwrap();
    assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
}
fn held_review(f: &Fixture) -> ObservedReview {
    review_observed_checked(
        &f.settings,
        &f.index,
        "one",
        vec![f.selection.clone()],
        &|| Ok(()),
    )
    .unwrap()
}
fn inventory_pass(f: &Fixture, held: &ObservedReview) {
    crate::recycle_impact::scan_with_content(
        &f.settings,
        None,
        std::slice::from_ref(&f.selection),
        &held.content(std::slice::from_ref(&f.selection)).unwrap(),
        &|| Ok(()),
    )
    .unwrap();
}
#[test]
fn held_sources_survive_both_inventory_passes_without_database_or_media_writes() {
    let f = Fixture::new();
    let before = (f.settings.total_changes(), f.index.total_changes());
    let held = held_review(&f);
    inventory_pass(&f, &held);
    inventory_pass(&f, &held);
    held.recheck(std::slice::from_ref(&f.selection), &|| Ok(()))
        .unwrap();
    assert_eq!(
        before,
        (f.settings.total_changes(), f.index.total_changes())
    );
    assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
}
#[test]
fn ai_work_store_is_opened_read_only_and_detects_changes_across_inventory_passes() {
    let f = Fixture::new();
    let path = f.root.join("ai-work.sqlite");
    assert!(readonly(&path).is_err());
    assert!(!path.exists());
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE jobs(workspace TEXT,root TEXT,path TEXT,modified INTEGER,bytes INTEGER,service TEXT,model TEXT,status TEXT,error TEXT,attempted INTEGER);CREATE TABLE exclusions(workspace TEXT,folder TEXT)").unwrap();
    db.execute(
        "INSERT INTO jobs VALUES('one',?1,?2,1,18,'semantic','fixture','pending',NULL,NULL)",
        params![f.selection.root, f.selection.path],
    )
    .unwrap();
    drop(db);
    let original = fs::read(&path).unwrap();
    let first = readonly(&path).unwrap();
    let held = held_review(&f);
    let selected = std::slice::from_ref(&f.selection);
    let content = held.content(selected).unwrap();
    let (_, stamp) = crate::recycle_impact::scan_with_ai_work(
        &f.settings,
        None,
        Some(&first),
        selected,
        &content,
        &|| Ok(()),
    )
    .unwrap();
    assert_eq!(first.total_changes(), 0);
    assert_eq!(fs::read(&path).unwrap(), original);
    Connection::open(&path)
        .unwrap()
        .execute("UPDATE jobs SET status='indexed'", [])
        .unwrap();
    let fresh = readonly(&path).unwrap();
    let (_, new_stamp) = crate::recycle_impact::scan_with_ai_work(
        &f.settings,
        None,
        Some(&fresh),
        selected,
        &content,
        &|| Ok(()),
    )
    .unwrap();
    assert_ne!(stamp, new_stamp);
    assert_eq!(fresh.total_changes(), 0);
    assert_eq!(
        fresh
            .query_row(
                "SELECT count(*) FROM pragma_table_info('jobs') WHERE name='source_version'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
        0
    );
    held.recheck(selected, &|| Ok(())).unwrap();
    assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
}
#[cfg(windows)]
#[test]
fn final_parent_check_rejects_replaced_intermediate_with_root_and_source_identity_unchanged() {
    let mut f = Fixture::new();
    let nested = f.root.join("nested");
    fs::create_dir(&nested).unwrap();
    let path = nested.join("photo.jpg");
    fs::rename(&f.selection.path, &path).unwrap();
    f.selection.path = path.to_string_lossy().into_owned();
    f.index
        .execute("UPDATE media SET path=?1", [&f.selection.path])
        .unwrap();
    let held = held_review(&f);
    assert!(held.parents.count() > held.folders.len());
    inventory_pass(&f, &held);
    let moved = f.root.join("moved.jpg");
    let old = f.root.join("old");
    fs::rename(&path, &moved).unwrap();
    fs::rename(&nested, &old).unwrap();
    fs::create_dir(&nested).unwrap();
    fs::rename(&moved, &path).unwrap();
    held.observations[0]
        .as_ref()
        .unwrap()
        .recheck(&path)
        .unwrap();
    held.folders
        .get(&f.selection.root)
        .unwrap()
        .as_ref()
        .unwrap()
        .recheck(&f.root)
        .unwrap();
    inventory_pass(&f, &held);
    assert!(held
        .recheck(std::slice::from_ref(&f.selection), &|| Ok(()))
        .is_err());
    assert_eq!(fs::read(path).unwrap(), b"synthetic original");
}
#[cfg(windows)]
#[test]
fn current_folder_observations_are_shared_per_root_and_feed_only_exact_binding_roots() {
    let f = Fixture::new();
    let alias = alias_selection(&f, "other.jpg", true);
    let selected = vec![f.selection.clone(), alias];
    let held = review_observed_checked(&f.settings, &f.index, "one", selected.clone(), &|| Ok(()))
        .unwrap();
    assert_eq!(held.folders.len(), 1);
    let content = held.content(&selected).unwrap();
    let identity = content[0]
        .as_ref()
        .unwrap()
        .recorded_root_identity
        .as_ref()
        .unwrap();
    assert_eq!(
        content[1].as_ref().unwrap().recorded_root_identity.as_ref(),
        Some(identity)
    );
    f.settings
        .execute_batch("CREATE TABLE xmp_folder_bindings(workspace TEXT,root TEXT,identity TEXT)")
        .unwrap();
    for root in [
        &f.selection.root,
        &f.root.parent().unwrap().to_string_lossy().into_owned(),
    ] {
        f.settings
            .execute(
                "INSERT INTO xmp_folder_bindings VALUES('removed',?1,?2)",
                params![root, identity],
            )
            .unwrap();
    }
    let changes = f.settings.total_changes();
    let (impact, _) = crate::recycle_impact::scan_with_content(
        &f.settings,
        None,
        &selected,
        &content,
        &|| Ok(()),
    )
    .unwrap();
    let value = serde_json::to_value(impact).unwrap();
    for item in value["items"].as_array().unwrap() {
        let refs: Vec<_> = item["references"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["kind"] == "xmp_folder_identity")
            .collect();
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0]["id"], f.selection.root);
    }
    held.recheck(&selected, &|| Ok(())).unwrap();
    assert_eq!(f.settings.total_changes(), changes);
}
#[cfg(windows)]
#[test]
fn final_folder_check_rejects_replaced_root_even_when_selected_source_identity_stays_current() {
    let mut f = Fixture::new();
    let root = f.root.join("selected");
    fs::create_dir(&root).unwrap();
    let source = root.join("photo.jpg");
    fs::rename(&f.selection.path, &source).unwrap();
    f.selection.root = root.to_string_lossy().into_owned();
    f.selection.path = source.to_string_lossy().into_owned();
    f.index
        .execute(
            "UPDATE media SET root=?1,path=?2",
            params![f.selection.root, f.selection.path],
        )
        .unwrap();
    f.settings
        .execute(
            "UPDATE user_data SET value=?1 WHERE key='openphoto.workspaces'",
            [serde_json::json!([{"id":"one","roots":[f.selection.root]}]).to_string()],
        )
        .unwrap();
    let held = held_review(&f);
    inventory_pass(&f, &held);
    let old = f.root.join("retained");
    let moved_source = f.root.join("moved.jpg");
    fs::rename(&f.selection.path, &moved_source).unwrap();
    fs::rename(&root, &old).unwrap();
    fs::create_dir(&root).unwrap();
    fs::rename(&moved_source, &f.selection.path).unwrap();
    held.observations[0]
        .as_ref()
        .unwrap()
        .recheck(Path::new(&f.selection.path))
        .unwrap();
    inventory_pass(&f, &held);
    assert!(held
        .recheck(std::slice::from_ref(&f.selection), &|| Ok(()))
        .unwrap_err()
        .contains("folder identity changed"));
    drop(held);
    fs::remove_dir(&old).unwrap();
    assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
}
#[test]
fn noncurrent_sources_do_not_open_roots_or_gain_recorded_folder_identity() {
    let f = Fixture::new();
    f.index
        .execute("UPDATE media SET source_version=NULL", [])
        .unwrap();
    let held = held_review(&f);
    assert!(held.folders.is_empty());
    assert_eq!(held.parents.count(), 0);
    assert!(held.content(std::slice::from_ref(&f.selection)).unwrap()[0].is_none());
    let f = Fixture::new();
    let mut held = held_review(&f);
    held.folders.clear();
    assert!(held.content(std::slice::from_ref(&f.selection)).is_err());
}
#[test]
fn replacement_after_inventory_fails_even_when_bytes_and_timestamp_match() {
    let f = Fixture::new();
    let held = held_review(&f);
    inventory_pass(&f, &held);
    let original = f.root.join("retained.jpg");
    let replacement = f.root.join("replacement.jpg");
    let time = fs::metadata(&f.selection.path).unwrap().modified().unwrap();
    fs::copy(&f.selection.path, &replacement).unwrap();
    fs::File::options()
        .write(true)
        .open(&replacement)
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(time))
        .unwrap();
    fs::rename(&f.selection.path, &original).unwrap();
    fs::rename(&replacement, &f.selection.path).unwrap();
    assert_eq!(
        crate::source_version::read(Path::new(&f.selection.path)).unwrap(),
        f.selection.expected_source_version
    );
    inventory_pass(&f, &held);
    assert!(held
        .recheck(std::slice::from_ref(&f.selection), &|| Ok(()))
        .unwrap_err()
        .contains("identity"));
    assert_eq!(fs::read(original).unwrap(), b"synthetic original");
    assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
}
#[test]
fn changed_link_counts_after_inventory_invalidate_held_sources() {
    for remove in [false, true] {
        let f = Fixture::new();
        let alias = f.root.join("alias.jpg");
        if remove {
            fs::hard_link(&f.selection.path, &alias).unwrap();
        }
        let held = held_review(&f);
        inventory_pass(&f, &held);
        if remove {
            fs::remove_file(&alias).unwrap();
        } else {
            fs::hard_link(&f.selection.path, &alias).unwrap();
        }
        assert!(held
            .recheck(std::slice::from_ref(&f.selection), &|| Ok(()))
            .is_err());
        assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
    }
}
#[test]
fn final_recheck_rejects_missing_paths_foreign_scope_and_cancellation() {
    let f = Fixture::new();
    let held = held_review(&f);
    assert!(held.recheck(&[], &|| Ok(())).is_err());
    let mut foreign = f.selection.clone();
    foreign.path = f.root.join("foreign.jpg").to_string_lossy().into_owned();
    assert!(held
        .recheck(&[foreign], &|| Ok(()))
        .unwrap_err()
        .contains("do not match"));
    assert_eq!(
        held.recheck(std::slice::from_ref(&f.selection), &|| Err(
            "synthetic cancellation".into()
        ))
        .unwrap_err(),
        "synthetic cancellation"
    );
    fs::rename(&f.selection.path, f.root.join("retained.jpg")).unwrap();
    assert!(held
        .recheck(std::slice::from_ref(&f.selection), &|| Ok(()))
        .is_err());
}
#[test]
fn identity_admission_requires_a_current_result_and_its_retained_observation() {
    let f = Fixture::new();
    let mut held = held_review(&f);
    let content = held.content(std::slice::from_ref(&f.selection)).unwrap();
    #[cfg(windows)]
    assert!(content[0].as_ref().unwrap().recorded_xmp_identity.is_some());
    #[cfg(not(windows))]
    assert!(content[0].as_ref().unwrap().recorded_xmp_identity.is_none());
    assert!(held.content(&[]).is_err());
    for status in [Status::Changed, Status::Unavailable, Status::Unverified] {
        held.report.items[0].status = status;
        assert!(held.content(std::slice::from_ref(&f.selection)).unwrap()[0].is_none());
    }
    held.report.items[0].status = Status::Current;
    held.observations[0] = None;
    assert!(held.content(std::slice::from_ref(&f.selection)).is_err());
}
#[cfg(windows)]
#[test]
fn inventory_errors_and_cancellation_release_retained_handles() {
    use std::os::windows::fs::OpenOptionsExt;
    for cancel in [false, true] {
        let f = Fixture::new();
        let result: Result<(), String> = (|| {
            let held = held_review(&f);
            assert!(fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&f.selection.path)
                .is_err());
            if cancel {
                held.recheck(std::slice::from_ref(&f.selection), &|| {
                    Err("synthetic cancellation".into())
                })?;
            }
            f.settings
                .execute(
                    "UPDATE user_data SET value='damaged' WHERE key='openphoto.workspaces'",
                    [],
                )
                .unwrap();
            crate::recycle_impact::scan_with_content(
                &f.settings,
                None,
                std::slice::from_ref(&f.selection),
                &held.content(std::slice::from_ref(&f.selection))?,
                &|| Ok(()),
            )?;
            Ok(())
        })();
        assert!(result.is_err());
        assert!(fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&f.selection.path)
            .is_ok());
        assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
    }
}
#[cfg(windows)]
#[test]
fn native_identity_and_hash_candidates_distinguish_selected_copies_from_hard_links() {
    use sha2::{Digest, Sha256};
    for hard_link in [false, true] {
        let f = Fixture::new();
        let alias = alias_selection(&f, "other.jpg", hard_link);
        let selected = vec![f.selection.clone(), alias];
        let held =
            review_observed_checked(&f.settings, &f.index, "one", selected.clone(), &|| Ok(()))
                .unwrap();
        let content = held.content(&selected).unwrap();
        let identity = content[0]
            .as_ref()
            .unwrap()
            .recorded_xmp_identity
            .as_ref()
            .unwrap();
        f.settings.execute_batch("CREATE TABLE xmp_operations(id INTEGER PRIMARY KEY,workspace TEXT,root TEXT,path TEXT,state TEXT,candidate_hash TEXT,original TEXT,candidate TEXT,original_hash TEXT,source_identity TEXT,source_hash TEXT)").unwrap();
        f.settings.execute("INSERT INTO xmp_operations VALUES(7,'removed',?1,?2,'applied',?3,NULL,'<xmp/>',NULL,?4,?5)",params![f.selection.root, f.root.join("older.jpg").to_string_lossy(),format!("{:x}",Sha256::digest(b"<xmp/>")),identity,content[0].as_ref().unwrap().sha256]).unwrap();
        let before = (f.settings.total_changes(), f.index.total_changes());
        let (impact, _) = crate::recycle_impact::scan_with_content(
            &f.settings,
            None,
            &selected,
            &content,
            &|| Ok(()),
        )
        .unwrap();
        let impact = serde_json::to_value(impact).unwrap();
        let first = impact["items"][0]["references"].as_array().unwrap();
        let second = impact["items"][1]["references"].as_array().unwrap();
        assert!(first.iter().any(|r| r["kind"] == "xmp_source_identity"));
        assert!(second.iter().any(|r| r["kind"] == "xmp_source_hash"));
        assert_eq!(
            second.iter().any(|r| r["kind"] == "xmp_source_identity"),
            hard_link
        );
        held.recheck(&selected, &|| Ok(())).unwrap();
        assert_eq!(
            before,
            (f.settings.total_changes(), f.index.total_changes())
        );
    }
}
/// Copy the in-memory stores into a disposable data folder below the fixture root.
#[cfg(windows)]
fn data_directory(f: &Fixture) -> std::path::PathBuf {
    let directory = f.root.join("data");
    fs::create_dir(&directory).unwrap();
    for (db, file) in [
        (&f.settings, "user-data.sqlite"),
        (&f.index, "media-index.sqlite"),
    ] {
        db.execute("VACUUM INTO ?1", [directory.join(file).to_str().unwrap()])
            .unwrap();
    }
    directory
}
#[cfg(windows)]
fn codes(report: &Review) -> Vec<&'static str> {
    assert_eq!(report.blocked, !report.blockers.is_empty());
    report.blockers.iter().map(|b| b.code).collect()
}
#[cfg(windows)]
#[test]
fn absent_optional_stores_are_limits_but_unreadable_stores_block_the_evidence() {
    let f = Fixture::new();
    let directory = data_directory(&f);
    let selected = std::slice::from_ref(&f.selection);
    let run = || review_stores(&directory, "one", selected, &|| Ok(()));
    let people_note = |report: &Review| {
        serde_json::to_string(&report.impact)
            .unwrap()
            .contains("People cache store is unavailable")
    };
    let report = run().unwrap();
    assert!(codes(&report).is_empty());
    assert!(people_note(&report));
    assert!(!directory.join("ai-faces.sqlite").exists());

    let people = directory.join("ai-faces.sqlite");
    let damaged = b"this is not a database file, but it is certainly present".repeat(20);
    fs::write(&people, &damaged).unwrap();
    let report = run().unwrap();
    assert_eq!(codes(&report), ["people_store_unreadable"]);
    assert!(!people_note(&report));
    assert_eq!(report.items[0].status, Status::Current);
    assert_eq!(fs::read(&people).unwrap(), damaged);
    let json = serde_json::to_value(&report).unwrap();
    assert_eq!(json["blocked"], true);
    assert_eq!(json["blockers"][0]["code"], "people_store_unreadable");
    assert!(json["blockers"][0]["message"].is_string());
    assert!(json["items"][0].get("blockers").is_none());
    assert!(json["items"][0].get("admitted").is_none());

    // Lost content is not the same as a store that was never created.
    fs::write(&people, b"").unwrap();
    assert_eq!(codes(&run().unwrap()), ["people_store_unreadable"]);
    fs::remove_file(&people).unwrap();
    Connection::open(&people)
        .unwrap()
        .execute_batch("CREATE TABLE people(id TEXT PRIMARY KEY,name TEXT)")
        .unwrap();
    assert!(codes(&run().unwrap()).is_empty());
    assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
}
#[cfg(windows)]
#[test]
fn complete_review_refuses_running_work_and_changes_nothing() {
    let f = Fixture::new();
    let directory = data_directory(&f);
    let files = || {
        let mut found: Vec<_> = fs::read_dir(&directory)
            .unwrap()
            .chain(fs::read_dir(&f.selection.root).unwrap())
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.is_file())
            .map(|path| (path.clone(), fs::read(&path).unwrap()))
            .collect();
        found.sort();
        found
    };
    let before = files();
    let work = crate::render_work::Work::default();
    let indexing = crate::ai_index::AiIndexState::default();
    let run = |check: &dyn Fn() -> Result<(), String>| {
        review_when_idle(
            &directory,
            "one",
            std::slice::from_ref(&f.selection),
            &work,
            &indexing,
            check,
        )
    };
    let report = run(&|| Ok(())).unwrap();
    assert!(report.read_only && !report.blocked);
    let active = work.begin().unwrap();
    assert!(run(&|| Ok(())).unwrap_err().contains("is running"));
    drop(active);
    // An export that starts and ends while the review reads the stores.
    let checks = std::cell::Cell::new(0);
    let error = run(&|| {
        checks.set(checks.get() + 1);
        if checks.get() == 5 {
            drop(work.begin()?);
        }
        Ok(())
    })
    .unwrap_err();
    assert!(error.contains("changed during cleanup review"), "{error}");
    assert_eq!(run(&|| Err("cancelled".into())).unwrap_err(), "cancelled");
    assert_eq!(before, files());
}
#[cfg(windows)]
#[test]
fn every_optional_store_reports_its_own_blocker() {
    let f = Fixture::new();
    let directory = data_directory(&f);
    for file in [
        "video-projects.sqlite",
        "ai-work.sqlite",
        "ai-embeddings.sqlite",
        "ai-embeddings-gemma2.sqlite",
        "ai-ocr.sqlite",
    ] {
        fs::write(directory.join(file), b"damaged").unwrap();
    }
    // A folder in place of the store exists, so it is not an absent store.
    fs::create_dir(directory.join("ai-faces.sqlite")).unwrap();
    let report = review_stores(
        &directory,
        "one",
        std::slice::from_ref(&f.selection),
        &|| Ok(()),
    )
    .unwrap();
    assert_eq!(
        codes(&report),
        [
            "projects_store_unreadable",
            "ai_work_store_unreadable",
            "image_search_store_unreadable",
            "gemma_search_store_unreadable",
            "text_recognition_store_unreadable",
            "people_store_unreadable",
        ]
    );
}
#[cfg(windows)]
#[test]
fn required_stores_distinguish_absence_from_damage_without_creating_files() {
    let f = Fixture::new();
    let directory = data_directory(&f);
    let run = || {
        review_stores(
            &directory,
            "one",
            std::slice::from_ref(&f.selection),
            &|| Ok(()),
        )
        .unwrap_err()
    };
    let index = directory.join("media-index.sqlite");
    fs::write(&index, b"damaged").unwrap();
    assert!(run().contains("Saved library index exists but is locked, damaged"));
    fs::remove_file(&index).unwrap();
    assert!(run().contains("Saved library index not found"));
    assert!(!index.exists());
    fs::write(directory.join("user-data.sqlite"), b"damaged").unwrap();
    assert!(run().contains("Saved settings store exists but is locked, damaged"));
}
#[test]
fn unverified_originals_block_the_evidence() {
    let f = Fixture::new();
    f.index
        .execute("UPDATE media SET source_version=NULL", [])
        .unwrap();
    let report = f.review();
    assert!(report.blocked);
    assert_eq!(report.blockers, [SOURCE_NOT_CURRENT]);
}

fn related<'a>(report: &'a Review, name: &str) -> Vec<&'a str> {
    report.items[0]
        .related
        .iter()
        .filter(|r| Path::new(&r.path).file_name().unwrap() == name)
        .map(|r| r.kind)
        .collect()
}
fn index_file(f: &Fixture, name: &str, live: Option<&str>) {
    f.index
        .execute(
            "INSERT OR REPLACE INTO media VALUES(?1,?2,1,NULL,?3)",
            params![
                f.selection.root,
                f.root.join(name).to_string_lossy().into_owned(),
                live
            ],
        )
        .unwrap();
}
#[test]
fn same_name_companions_are_reported_and_preserved() {
    let f = Fixture::new();
    let companions = ["photo.MOV", "photo.cr2", "photo.AAE", "photo.xmp"];
    for name in companions
        .iter()
        .chain(&["photo.txt", "photo2.mov", "other.aae"])
    {
        fs::write(f.root.join(name), name).unwrap();
    }
    fs::create_dir(f.root.join("photo.dng")).unwrap();
    let report = f.review();
    assert_eq!(related(&report, "photo.MOV"), ["live_stem_match"]);
    assert_eq!(related(&report, "photo.cr2"), ["raw_jpeg_match"]);
    assert_eq!(related(&report, "photo.AAE"), ["aae_sidecar"]);
    assert_eq!(related(&report, "photo.xmp"), ["xmp_shared_candidate"]);
    assert_eq!(report.items[0].related.len(), 4);
    assert!(report.items[0]
        .notes
        .iter()
        .any(|note| note.contains("owner is unclear")));
    assert!(!report.blocked);
    for name in companions {
        assert_eq!(fs::read(f.root.join(name)).unwrap(), name.as_bytes());
    }
}
#[test]
fn a_selected_raw_file_reports_its_jpeg() {
    let mut f = Fixture::new();
    let raw = f.root.join("photo.nef");
    fs::copy(&f.selection.path, &raw).unwrap();
    f.selection.path = raw.to_string_lossy().into_owned();
    f.selection.expected_source_version = crate::source_version::read(&raw).unwrap();
    f.index
        .execute(
            "INSERT INTO media VALUES(?1,?2,18,?3,NULL)",
            params![
                f.selection.root,
                f.selection.path,
                f.selection.expected_source_version
            ],
        )
        .unwrap();
    assert_eq!(related(&f.review(), "photo.jpg"), ["raw_jpeg_match"]);
}
#[test]
fn live_name_pairs_follow_the_library_rule() {
    // Two possible images: the Library does not pair them, so only a note remains.
    let f = Fixture::new();
    fs::write(f.root.join("photo.mov"), b"m").unwrap();
    fs::write(f.root.join("photo.heic"), b"h").unwrap();
    let report = f.review();
    assert!(related(&report, "photo.mov").is_empty());
    assert!(report.items[0]
        .notes
        .iter()
        .any(|note| note.contains("does not pair them")));
    // The HEIC is already paired by identifier elsewhere, which leaves one image.
    index_file(&f, "photo.heic", Some("pair"));
    index_file(&f, "renamed.mov", Some(" pair "));
    assert_eq!(related(&f.review(), "photo.mov"), ["live_stem_match"]);
    // Once the video itself is paired by identifier it is no longer available.
    index_file(&f, "renamed.mov", None);
    index_file(&f, "photo.mov", Some("pair"));
    assert!(related(&f.review(), "photo.mov").is_empty());
    // MP4 pairs only by identifier in the Library, never by name.
    let f = Fixture::new();
    fs::write(f.root.join("photo.mp4"), b"m").unwrap();
    assert!(related(&f.review(), "photo.mp4").is_empty());
}
#[test]
fn folder_listing_is_bounded_and_discloses_an_incomplete_inventory() {
    let f = Fixture::new();
    for name in ["a.txt", "b.txt", "c.txt"] {
        fs::write(f.root.join(name), b"x").unwrap();
    }
    let run = |limit| {
        let mut item = inspect(&f.index, &f.selection, &mut 100).unwrap();
        companions::observe_limited(
            &f.index,
            std::slice::from_ref(&f.selection.root),
            std::slice::from_ref(&f.selection),
            vec![&mut item],
            limit,
            &|| Ok(()),
        )
        .unwrap();
        item.blockers
    };
    assert_eq!(run(2), [companions::INCOMPLETE]);
    assert!(run(4).is_empty());
}
#[test]
fn companions_changed_during_review_require_a_new_review() {
    for change in ["create", "edit", "replace", "remove"] {
        let f = Fixture::new();
        let sidecar = f.root.join("photo.xmp");
        if change != "create" {
            fs::write(&sidecar, b"before").unwrap();
        }
        let held = held_review(&f);
        let selected = std::slice::from_ref(&f.selection);
        held.recheck(selected, &|| Ok(())).unwrap();
        match change {
            "remove" => fs::remove_file(&sidecar).unwrap(),
            "replace" => {
                // Equal bytes and time: only the retained identity shows this.
                let next = f.root.join("next.tmp");
                let time = fs::metadata(&sidecar).unwrap().modified().unwrap();
                fs::write(&next, b"before").unwrap();
                fs::File::options()
                    .write(true)
                    .open(&next)
                    .unwrap()
                    .set_times(fs::FileTimes::new().set_modified(time))
                    .unwrap();
                fs::rename(&sidecar, f.root.join("held.tmp")).unwrap();
                fs::rename(&next, &sidecar).unwrap();
            }
            _ => fs::write(&sidecar, b"changed later").unwrap(),
        }
        assert!(held
            .recheck(selected, &|| Ok(()))
            .unwrap_err()
            .contains("changed, review again"));
        assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
    }
}
#[test]
fn unrelated_files_and_rows_do_not_invalidate_a_review() {
    let f = Fixture::new();
    let held = held_review(&f);
    let selected = std::slice::from_ref(&f.selection);
    fs::write(f.root.join("holiday.xmp"), b"unrelated").unwrap();
    index_file(&f, "holiday.jpg", Some("other"));
    held.recheck(selected, &|| Ok(())).unwrap();
    held.companions
        .recheck_index(
            &f.index,
            std::slice::from_ref(&f.selection.root),
            selected,
            &|| Ok(()),
        )
        .unwrap();
}
#[test]
fn index_changes_during_review_require_a_new_review() {
    for sql in [
        "UPDATE media SET source_version='newer' WHERE path LIKE '%photo.jpg'",
        "UPDATE media SET live_asset_id='late' WHERE path LIKE '%photo.jpg'",
        "UPDATE media SET live_asset_id='pair' WHERE path LIKE '%renamed.jpg'",
        "DELETE FROM media WHERE path LIKE '%photo.jpg'",
    ] {
        let f = Fixture::new();
        fs::write(f.root.join("photo.mov"), b"m").unwrap();
        index_file(&f, "photo.mov", Some("pair"));
        index_file(&f, "renamed.jpg", None);
        let held = held_review(&f);
        let check = || {
            held.companions.recheck_index(
                &f.index,
                std::slice::from_ref(&f.selection.root),
                std::slice::from_ref(&f.selection),
                &|| Ok(()),
            )
        };
        check().unwrap();
        assert_eq!(f.index.execute(sql, []).unwrap(), 1);
        assert!(check().unwrap_err().contains("changed, review again"));
    }
}

/// Hide most rows of one page of the queue, as a lost write can. The rest of the
/// file stays readable, so only a page check can notice it.
#[cfg(windows)]
#[test]
fn a_damaged_store_of_a_large_library_blocks_the_review() {
    let f = Fixture::new();
    let directory = data_directory(&f);
    let file = directory.join("ai-work.sqlite");
    let db = Connection::open(&file).unwrap();
    // Above the old 32 MiB limit of the page check, and at most 64 MiB.
    db.query_row("PRAGMA max_page_count=16384", [], |r| r.get::<_, i64>(0))
        .unwrap();
    db.execute_batch("CREATE TABLE jobs(workspace TEXT,root TEXT,path TEXT,modified INTEGER,bytes INTEGER,service TEXT,model TEXT,status TEXT,error TEXT,attempted INTEGER,source_version TEXT,PRIMARY KEY(workspace,root,path,service))").unwrap();
    let insert = |count: i64, path: &str| {
        db.execute("WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM n WHERE i<?1-1) INSERT INTO jobs SELECT 'one',?2,replace(?3,'NUMBER',printf('%06d',i)),10,1000,'semantic',?4,'indexed',NULL,20,'source-v1' FROM n", params![count, f.selection.root, path, "m".repeat(200)]).unwrap();
    };
    insert(60_000, &f.root.join("before-NUMBER.jpg").to_string_lossy());
    insert(1, &f.selection.path);
    drop(db);
    let size = fs::metadata(&file).unwrap().len();
    assert!(size > 32 << 20, "{size}");
    let run = || {
        review_stores(
            &directory,
            "one",
            std::slice::from_ref(&f.selection),
            &|| Ok(()),
        )
        .unwrap()
    };
    let queued = |report: &Review| {
        serde_json::to_string(&report.impact)
            .unwrap()
            .contains("\"ai_job\"")
    };
    let started = std::time::Instant::now();
    let report = run();
    println!(
        "REVIEW with a {} MiB queue: {:?}",
        size >> 20,
        started.elapsed()
    );
    assert!(queued(&report) && !report.blocked);

    let mut bytes = fs::read(&file).unwrap();
    let selected = f.selection.path.as_bytes();
    let mut hidden = 0;
    // Index leaf pages start with 10 and hold their cell count at offset 3.
    for page in bytes.as_chunks_mut::<4096>().0 {
        if page[0] == 10 && page.windows(selected.len()).any(|part| part == selected) {
            hidden += u16::from_be_bytes([page[3], page[4]]);
            page[3..5].copy_from_slice(&1_u16.to_be_bytes());
        }
    }
    assert!(hidden > 1);
    fs::write(&file, &bytes).unwrap();
    let report = run();
    assert!(!queued(&report), "the damage hides the selected file");
    assert_eq!(codes(&report), ["ai_work_store_unreadable"]);
}

/// A long scan of the other stores must not make a rating or setting fail to save.
#[cfg(windows)]
#[test]
fn settings_can_be_saved_while_the_other_stores_are_scanned() {
    let f = Fixture::new();
    let directory = data_directory(&f);
    let work = Connection::open_in_memory().unwrap();
    work.execute_batch("CREATE TABLE exclusions(workspace TEXT,folder TEXT);
        WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM n WHERE i<49) INSERT INTO exclusions SELECT 'one','C:/Generated/'||i FROM n").unwrap();
    let file = directory.join("user-data.sqlite");
    let settings = readonly(&file).unwrap();
    let writer = Connection::open(&file).unwrap();
    writer.busy_timeout(std::time::Duration::ZERO).unwrap();
    let saved = std::cell::Cell::new(0);
    crate::recycle_impact::scan_with_ai_work(
        &settings,
        None,
        Some(&work),
        std::slice::from_ref(&f.selection),
        &[None],
        &|| {
            let save = "INSERT OR REPLACE INTO user_data VALUES('openphoto.later','1')";
            saved.set(saved.get() + usize::from(writer.execute(save, []).is_ok()));
            Ok(())
        },
    )
    .unwrap();
    assert!(saved.get() >= 50, "{}", saved.get());
}
/// Lost library or settings rows would hide companions, metadata history and ratings.
#[cfg(windows)]
#[test]
fn damaged_pages_in_a_required_store_stop_the_review() {
    for name in ["media-index.sqlite", "user-data.sqlite"] {
        let f = Fixture::new();
        let directory = data_directory(&f);
        let file = directory.join(name);
        // A separate table: the review itself never reads the damaged page.
        let db = Connection::open(&file).unwrap();
        db.execute_batch("CREATE TABLE unrelated(value TEXT); INSERT INTO unrelated VALUES('x')")
            .unwrap();
        let page: usize = db
            .query_row(
                "SELECT rootpage FROM sqlite_schema WHERE name='unrelated'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        drop(db);
        let run = || {
            review_stores(
                &directory,
                "one",
                std::slice::from_ref(&f.selection),
                &|| Ok(()),
            )
        };
        assert!(!run().unwrap().blocked);
        let mut bytes = fs::read(&file).unwrap();
        bytes[(page - 1) * 4096..page * 4096].fill(0xff);
        fs::write(&file, &bytes).unwrap();
        let error = run().unwrap_err();
        assert!(error.contains("locked, damaged or unreadable"), "{error}");
    }
}
