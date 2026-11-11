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
