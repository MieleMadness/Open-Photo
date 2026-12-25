use super::{
    photos::Exclusions,
    store::{default_root, Store},
    tests::{seed_settings, switch},
    *,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command},
};

/// Disposable settings and store folders. Nothing touches real app data.
pub(super) struct Fixture(pub(super) PathBuf);

impl Fixture {
    pub(super) fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "open-photo-family-store-{}",
            crate::video_project::id()
        ));
        fs::create_dir(&directory).unwrap();
        let fixture = Self(directory);
        seed_settings(&fixture.settings());
        fixture
    }
    pub(super) fn settings(&self) -> Connection {
        // As each command opens the saved settings.
        crate::user_data::open(&self.0.join("settings.sqlite")).unwrap()
    }
    pub(super) fn root(&self) -> PathBuf {
        self.0.join("family-tree-v1")
    }
    /// As each command opens the AI queue, which holds the excluded folders.
    pub(super) fn queue(&self) -> Connection {
        crate::ai_index::open(&self.0.join("ai-work.sqlite")).unwrap()
    }
    pub(super) fn exclusions(&self) -> Result<Exclusions, String> {
        Exclusions::read(self.queue(), "one")
    }
    pub(super) fn spawn(&self, step: &str) -> Child {
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "family_tree::store_tests::separate_app_instance"])
            .env("OPENPHOTO_FAMILY_STORE_FIXTURE", &self.0)
            .env("OPENPHOTO_FAMILY_STORE_STEP", step)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn names(store: &Store<'_>, table: &str) -> Vec<String> {
    let column = if table == "persons" {
        "display_name"
    } else {
        "name"
    };
    store
        .read(|db| {
            db.prepare(&format!("SELECT {column} FROM {table} ORDER BY 1"))?
                .query_map([], |row| row.get(0))?
                .collect()
        })
        .unwrap()
        .unwrap()
        .value
}

fn files(directory: &Path) -> usize {
    fs::read_dir(directory).unwrap().count()
}

/// As `ai_index_exclude` saves it.
pub(super) fn exclude(queue: &Connection, workspace: &str, folder: &str) {
    queue
        .execute(
            "INSERT OR IGNORE INTO exclusions VALUES(?1,?2)",
            [workspace, folder],
        )
        .unwrap();
}

pub(super) fn include_all(queue: &Connection) {
    queue.execute("DELETE FROM exclusions", []).unwrap();
}

pub(super) fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

#[test]
fn looking_for_a_tree_creates_nothing_and_creating_twice_keeps_records() {
    assert!(default_root()
        .unwrap()
        .ends_with(Path::new("Open-Photo").join("family-tree-v1")));
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    assert_eq!(store.read(|_| Ok(())).unwrap(), None);
    assert!(store.add_dataset("Too early").is_err());
    assert!(store.backup(&fixture.0.join("none.sqlite")).is_err());
    assert!(!root.exists());

    assert_eq!(store.create().unwrap().workspace, "one");
    let dataset = store.add_dataset("Fictional").unwrap().value;
    store.add_person(&dataset, "Avery").unwrap();
    store.create().unwrap();
    assert_eq!(names(&store, "persons"), ["Avery"]);
    assert_eq!(files(&root), 1);
    // A read can never modify the tree.
    assert!(store
        .read(|db| db.execute("DELETE FROM persons", []))
        .is_err());
    assert_eq!(names(&store, "persons"), ["Avery"]);
}

#[test]
fn requests_reach_only_the_workspace_they_were_issued_for() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let one = Store::new(&root, &settings, "one");
    let two = Store::new(&root, &settings, "two");
    assert!(two.create().is_err());
    one.create().unwrap();
    let dataset = one.add_dataset("First family").unwrap().value;

    switch(&settings, "two");
    two.create().unwrap();
    // These were queued for "one" before the switch.
    assert!(one.add_dataset("Late").is_err());
    assert!(one.add_person(&dataset, "Late").is_err());
    assert!(one.read(|_| Ok(())).is_err());
    assert!(one.create().is_err());
    assert!(names(&two, "datasets").is_empty());
    // A record ID from another workspace has no meaning here.
    assert!(two.add_person(&dataset, "Avery").is_err());

    switch(&settings, "one");
    assert_eq!(names(&one, "datasets"), ["First family"]);
    // A copied file still belongs to its original workspace.
    fs::copy(one.path(), two.path()).unwrap();
    switch(&settings, "two");
    assert!(two.read(|_| Ok(())).is_err());
    assert!(two.add_dataset("Wrong owner").is_err());
}

#[test]
fn a_reader_releases_the_tree_before_waiting_for_a_writer_to_publish() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    store.create().unwrap();
    let mut writer = None;
    let answer = store.read(|_| {
        // Reproduce a second app about to commit while the reader has a snapshot.
        let tree = Connection::open(store.path())?;
        tree.busy_timeout(Duration::from_secs(2))?;
        tree.execute_batch("BEGIN IMMEDIATE; INSERT INTO datasets(name) VALUES('Other app')")?;
        let other = fixture.settings();
        other.execute_batch("BEGIN IMMEDIATE")?;
        writer = Some(std::thread::spawn(move || {
            tree.execute_batch("COMMIT")?;
            other.execute_batch("ROLLBACK")
        }));
        Ok(())
    });
    writer.unwrap().join().unwrap().unwrap();
    assert!(answer.unwrap().is_some());
    assert_eq!(names(&store, "datasets"), ["Other app"]);
}

#[test]
fn answers_are_withheld_when_the_workspace_changes_while_reading() {
    let fixture = Fixture::new();
    let (settings, other, root) = (fixture.settings(), fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    store.create().unwrap();
    let late = store.read(|_| {
        switch(&other, "two");
        switch(&other, "one");
        Ok(())
    });
    assert!(late.is_err());
    assert!(store.read(|_| Ok(())).unwrap().is_some());
}

#[test]
fn workspace_ids_cannot_choose_a_path_or_share_a_tree() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let ids = ["../../escape", "C:\\escape", "CON", "a", "A", "été", "a:b"];
    let saved: Vec<_> = ids
        .iter()
        .map(|id| serde_json::json!({ "id": id }))
        .collect();
    settings
        .execute(
            "UPDATE user_data SET value=?1 WHERE key='openphoto.workspaces'",
            [serde_json::to_string(&saved).unwrap()],
        )
        .unwrap();
    for id in ids {
        switch(&settings, id);
        let store = Store::new(&root, &settings, id);
        assert_eq!(store.path().parent(), Some(root.as_path()));
        store.create().unwrap();
        store.add_dataset(id).unwrap();
        assert_eq!(names(&store, "datasets"), [id]);
    }
    assert_eq!(files(&root), ids.len());
}

#[test]
fn unreadable_newer_and_foreign_files_are_kept() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    store.create().unwrap();
    let path = store.path();
    let refuse = |message: &str| {
        let before = fs::read(&path).unwrap();
        for error in [
            store.read(|_| Ok(())).unwrap_err(),
            store.create().unwrap_err(),
            store.add_dataset("Refused").unwrap_err(),
        ] {
            assert!(error.message.contains(message), "{error:?}");
        }
        assert_eq!(fs::read(&path).unwrap(), before);
    };
    let db = Connection::open(&path).unwrap();
    db.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
        .unwrap();
    refuse("newer version");
    db.pragma_update(None, "application_id", 7).unwrap();
    refuse("not a Family Tree");
    drop(db);
    fs::write(&path, b"").unwrap();
    refuse("not a Family Tree");
    fs::write(&path, vec![b'x'; 8192]).unwrap();
    refuse("could not be read");
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    assert!(store.create().unwrap_err().message.contains("regular file"));
}

#[test]
fn orphaned_recovery_files_block_a_replacement_tree() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    store.create().unwrap();
    let backup = fixture.0.join("backup.sqlite");
    store.backup(&backup).unwrap();
    fs::remove_file(store.path()).unwrap();
    for suffix in ["-journal", "-wal", "-shm"] {
        let pending = sidecar(&store.path(), suffix);
        fs::write(&pending, b"pending recovery").unwrap();
        assert!(store.create().is_err());
        assert!(store.restore(&backup, None).is_err());
        assert!(store.read(|_| Ok(())).is_err());
        assert_eq!(fs::read(&pending).unwrap(), b"pending recovery");
        assert_eq!(files(&root), 1);
        fs::remove_file(pending).unwrap();
    }
    store.restore(&backup, None).unwrap();
}

#[test]
fn an_older_store_migrates_when_opened() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    seed_version_one(&store, &root);
    assert_eq!(names(&store, "datasets"), ["Original"]);
    store.add_person("original", "Avery").unwrap();
    assert_eq!(names(&store, "persons"), ["Avery"]);
}

/// The oldest layout, with one family.
fn seed_version_one(store: &Store<'_>, root: &Path) {
    fs::create_dir(root).unwrap();
    let old = Connection::open(store.path()).unwrap();
    old.execute_batch(include_str!("schema.sql")).unwrap();
    old.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    old.pragma_update(None, "user_version", 1).unwrap();
    old.execute_batch(
        "INSERT INTO family_owner VALUES(1,'one');
         INSERT INTO datasets VALUES('original','Original');",
    )
    .unwrap();
}

#[test]
fn a_migration_that_cannot_finish_leaves_the_older_tree_as_it_was() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    seed_version_one(&store, &root);
    let before = fs::read(store.path()).unwrap();
    settings.busy_timeout(Duration::ZERO).unwrap();
    // Another window is saving a setting, so the update cannot be published.
    let other = fixture.settings();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    for _ in 0..2 {
        assert_eq!(store.status().unwrap_err().code, Code::Busy);
        assert_eq!(fs::read(store.path()).unwrap(), before);
    }
    other.execute_batch("ROLLBACK").unwrap();
    // A request for another workspace never starts it.
    switch(&other, "two");
    assert_eq!(store.status().unwrap_err().code, Code::WorkspaceChanged);
    assert_eq!(fs::read(store.path()).unwrap(), before);
    switch(&other, "one");
    assert_eq!(names(&store, "datasets"), ["Original"]);
    assert_ne!(fs::read(store.path()).unwrap(), before);
    assert_eq!(files(&root), 1);
}

#[test]
fn two_app_instances_update_an_older_tree_together() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    seed_version_one(&store, &root);
    let instances = [fixture.spawn("left"), fixture.spawn("right")];
    for output in instances.map(|child| child.wait_with_output().unwrap()) {
        assert!(output.status.success(), "{output:?}");
    }
    let found = names(&store, "datasets");
    assert_eq!(found.len(), 21);
    assert!(found.contains(&"Original".to_string()));
}

#[test]
fn restore_fills_an_empty_workspace_and_never_replaces_a_tree() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    store.create().unwrap();
    let dataset = store.add_dataset("Fictional").unwrap().value;
    store.add_person(&dataset, "Avery").unwrap();
    let backup = fixture.0.join("backup.sqlite");
    store.backup(&backup).unwrap();
    store.add_person(&dataset, "Casey").unwrap();
    assert!(store
        .restore(&backup, None)
        .unwrap_err()
        .message
        .contains("already has"));
    assert_eq!(names(&store, "persons"), ["Avery", "Casey"]);

    fs::remove_file(store.path()).unwrap();
    store.restore(&backup, None).unwrap();
    // The restored tree keeps its identities and accepts new records.
    store.add_person(&dataset, "Blake").unwrap();
    assert_eq!(names(&store, "persons"), ["Avery", "Blake"]);
}

/// Child process body for the tests below. A normal test run returns at once.
#[test]
fn separate_app_instance() {
    let Some(folder) = std::env::var_os("OPENPHOTO_FAMILY_STORE_FIXTURE") else {
        return;
    };
    let directory = PathBuf::from(folder);
    assert_eq!(directory.parent(), Some(std::env::temp_dir().as_path()));
    assert!(directory
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with("open-photo-family-store-")));
    // The parent removes the fixture, so never run this child's destructor.
    let fixture = std::mem::ManuallyDrop::new(Fixture(directory));
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    match std::env::var("OPENPHOTO_FAMILY_STORE_STEP")
        .unwrap()
        .as_str()
    {
        "crash" => {
            let db = Connection::open(store.path()).unwrap();
            // A tiny cache spills uncommitted pages into the database file, so
            // only the rollback journal can recover the earlier records.
            db.execute_batch(
                "PRAGMA synchronous=FULL; PRAGMA cache_size=1; BEGIN IMMEDIATE;
                 UPDATE persons SET display_name='Interrupted';
                 WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<5000)
                 INSERT INTO datasets(name) SELECT 'Interrupted ' || i FROM n;",
            )
            .unwrap();
            std::process::abort();
        }
        "exclude" => {
            let folder = fixture.0.join("Pictures");
            exclude(&fixture.queue(), "one", folder.to_str().unwrap());
        }
        name => {
            store.create().unwrap();
            for i in 0..10 {
                store.add_dataset(&format!("{name} {i}")).unwrap();
            }
        }
    }
}

#[test]
fn an_interrupted_write_rolls_back_when_the_tree_is_next_opened() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    store.create().unwrap();
    let dataset = store.add_dataset("Fictional").unwrap().value;
    store.add_person(&dataset, "Avery").unwrap();
    let before = fs::read(store.path()).unwrap();

    assert!(!fixture.spawn("crash").wait().unwrap().success());
    assert!(sidecar(&store.path(), "-journal").exists());
    assert_ne!(fs::read(store.path()).unwrap(), before);

    assert_eq!(names(&store, "persons"), ["Avery"]);
    assert_eq!(names(&store, "datasets"), ["Fictional"]);
    assert!(!sidecar(&store.path(), "-journal").exists());
    store.add_person(&dataset, "Casey").unwrap();
}

#[test]
fn two_app_instances_create_one_tree_and_keep_every_record() {
    let fixture = Fixture::new();
    let instances = [fixture.spawn("left"), fixture.spawn("right")];
    let outputs = instances.map(|child| child.wait_with_output().unwrap());
    for output in outputs {
        assert!(output.status.success(), "{output:?}");
    }
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    assert_eq!(names(&store, "datasets").len(), 20);
    assert_eq!(files(&root), 1);
}

#[test]
fn a_backup_from_any_earlier_version_can_be_restored() {
    let steps = [
        include_str!("schema.sql"),
        ARCHIVE_PERSONS,
        PROFILES,
        PHOTOS,
        EVENTS,
        PORTRAITS,
    ];
    // A new version needs its step here.
    assert_eq!(steps.len() as i64, SCHEMA_VERSION);
    for version in 1..=SCHEMA_VERSION + 1 {
        let fixture = Fixture::new();
        let (settings, root) = (fixture.settings(), fixture.root());
        let store = Store::new(&root, &settings, "one");
        let backup = fixture.0.join("earlier.sqlite");
        let old = Connection::open(&backup).unwrap();
        for step in steps.iter().take(version as usize) {
            old.execute_batch(step).unwrap();
        }
        old.pragma_update(None, "application_id", APPLICATION_ID)
            .unwrap();
        old.pragma_update(None, "user_version", version).unwrap();
        old.execute_batch(
            "INSERT INTO family_owner VALUES(1,'one');
             INSERT INTO datasets VALUES('original','Original');
             INSERT INTO persons(dataset_id,id,display_name) VALUES('original','kept-id','Avery');",
        )
        .unwrap();
        drop(old);
        let before = fs::read(&backup).unwrap();
        // Another workspace takes it only after a confirmation, whatever its version.
        switch(&settings, "two");
        let other = Store::new(&root, &settings, "two");
        let asked = other.restore(&backup, None);
        assert!(!other.path().exists());
        if version > SCHEMA_VERSION {
            assert_eq!(asked.unwrap_err().code, Code::NewerDatabase);
            let confirmed = other.restore(&backup, Some("anything"));
            assert_eq!(confirmed.unwrap_err().code, Code::NewerDatabase);
            assert!(!other.path().exists());
        } else {
            let review = asked.unwrap().value.unwrap();
            let restored = other.restore(&backup, Some(&review.fingerprint));
            assert_eq!(restored.unwrap().value, None);
            assert_eq!(names(&other, "persons"), ["Avery"]);
            other.add_person("original", "Added").unwrap();
        }
        switch(&settings, "one");
        if version > SCHEMA_VERSION {
            let error = store.restore(&backup, None).unwrap_err();
            assert_eq!(error.code, Code::NewerDatabase);
            assert!(!store.path().exists());
        } else {
            store.restore(&backup, None).unwrap();
            assert_eq!(names(&store, "datasets"), ["Original"]);
            let now: i64 = store
                .query(|db| db.pragma_query_value(None, "user_version", |row| row.get(0)))
                .unwrap()
                .value;
            assert_eq!(now, SCHEMA_VERSION);
            store.add_person("original", "Casey").unwrap();
        }
        // The chosen file is only read, and nothing is left beside it.
        assert_eq!(fs::read(&backup).unwrap(), before);
        assert!(!sidecar(&backup, "-journal").exists());
    }
}

#[test]
fn a_confirmed_backup_from_elsewhere_never_replaces_a_tree() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let one = Store::new(&root, &settings, "one");
    one.create().unwrap();
    one.add_dataset("First").unwrap();
    let backup = fixture.0.join("one.sqlite");
    one.backup(&backup).unwrap();
    let (saved, live) = (fs::read(&backup).unwrap(), fs::read(one.path()).unwrap());

    switch(&settings, "two");
    let two = Store::new(&root, &settings, "two");
    two.create().unwrap();
    two.add_dataset("Second").unwrap();
    let (before, tree) = (fs::read(two.path()).unwrap(), two.path());
    let aside = fixture.0.join("second.sqlite");
    fs::rename(&tree, &aside).unwrap();
    let review = two.restore(&backup, None).unwrap().value.unwrap();
    // The other tree returns between the question and the answer.
    fs::rename(&aside, &tree).unwrap();
    let confirm = |source: &Path| two.restore(source, Some(&review.fingerprint));
    assert_eq!(confirm(&backup).unwrap_err().code, Code::TreeExists);
    assert_eq!(fs::read(&tree).unwrap(), before);
    fs::remove_file(&tree).unwrap();

    // A confirmation does not accept a damaged file.
    let damaged = fixture.0.join("damaged.sqlite");
    fs::write(&damaged, &saved[..saved.len() / 2]).unwrap();
    assert_eq!(confirm(&damaged).unwrap_err().code, Code::InvalidSnapshot);
    assert!(!two.path().exists());

    confirm(&backup).unwrap();
    assert_eq!(names(&two, "datasets"), ["First"]);
    two.add_dataset("Only here").unwrap();
    // The restored tree is this workspace's own from now on.
    let again = fixture.0.join("two.sqlite");
    two.backup(&again).unwrap();
    // The backup and the tree it came from stay as they were.
    assert_eq!(fs::read(&backup).unwrap(), saved);
    assert_eq!(fs::read(one.path()).unwrap(), live);
    switch(&settings, "one");
    assert_eq!(names(&one, "datasets"), ["First"]);
}
