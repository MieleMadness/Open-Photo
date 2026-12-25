use super::{
    commands::{absolute, deliver, Failure},
    snapshot::REJECTED,
    store::{Delivery, Store},
    store_tests::{sidecar, Fixture},
    tests::switch,
    *,
};
use std::{fs, path::PathBuf, sync::mpsc, thread};
use tauri::async_runtime::{block_on, spawn};

type Location = Result<(PathBuf, Connection), Error>;

fn locate(fixture: &Fixture) -> impl FnOnce() -> Location + Send + 'static {
    let location = (fixture.root(), fixture.settings());
    move || Ok(location)
}

fn run<T: Send + 'static>(
    fixture: &Fixture,
    workspace: &str,
    work: impl FnOnce(&Store<'_>) -> Result<Delivery<T>, Error> + Send + 'static,
) -> Result<Delivery<T>, Failure> {
    block_on(deliver(workspace.into(), locate(fixture), work))
}

fn code<T: std::fmt::Debug>(reply: Result<Delivery<T>, Failure>) -> Code {
    reply.unwrap_err().code
}

/// Type-checks the arguments and replies that `lib.rs` will need. Never called,
/// so no command can reach the real settings or store from a test.
#[test]
fn commands_fit_the_window_handler_without_being_registered() {
    fn fits(_: impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool) {}
    fits(tauri::generate_handler![
        super::commands::family_tree_status,
        super::commands::family_tree_create,
        super::commands::family_tree_add_dataset,
        super::commands::family_tree_add_person,
        super::commands::family_tree_datasets,
        super::commands::family_tree_people,
        super::commands::family_tree_profile,
        super::commands::family_tree_graph,
        super::commands::family_tree_sources,
        super::commands::family_tree_timeline,
        super::commands::family_tree_places,
        super::commands::family_tree_event,
        super::commands::family_tree_photos,
        super::commands::family_tree_portraits,
        super::commands::family_tree_photo_people,
        super::commands::family_tree_preview,
        super::commands::family_tree_link_photo,
        super::commands::family_tree_relink_photos,
        super::commands::family_tree_change,
        super::commands::family_tree_gedcom_preview,
        super::commands::family_tree_gedcom_import,
        super::commands::family_tree_gedcom_export,
        super::commands::family_tree_backup,
        super::commands::family_tree_restore,
    ]);
}

#[test]
fn every_answer_names_its_workspace_and_runs_off_the_calling_thread() {
    let fixture = Fixture::new();
    let caller = thread::current().id();
    let status = run(&fixture, "one", move |store| {
        assert_ne!(thread::current().id(), caller);
        store.status()
    });
    assert_eq!(
        serde_json::to_value(status.unwrap()).unwrap(),
        serde_json::json!({"workspace": "one", "value": false})
    );
    assert!(!fixture.root().exists());

    assert_eq!(
        serde_json::to_value(run(&fixture, "one", |store| store.create()).unwrap()).unwrap(),
        serde_json::json!({"workspace": "one", "value": null})
    );
    assert!(run(&fixture, "one", |store| store.status()).unwrap().value);
    let dataset = run(&fixture, "one", |store| store.add_dataset("Fictional"))
        .unwrap()
        .value;
    let person = run(&fixture, "one", move |store| {
        store.add_person(&dataset, "Avery")
    });
    assert_eq!(person.unwrap().workspace, "one");

    let refused = run(&fixture, "two", |store| store.status()).unwrap_err();
    assert_eq!(
        serde_json::to_value(refused).unwrap(),
        serde_json::json!({
            "workspace": "two",
            "code": "workspace_changed",
            "message": "This request belongs to another workspace. Reopen Family Tree."
        })
    );
}

#[test]
fn a_request_delayed_past_a_switch_finishes_late_and_changes_nothing() {
    let fixture = Fixture::new();
    run(&fixture, "one", |store| store.create()).unwrap();
    let (resume, waiting) = mpsc::channel::<()>();
    let ready = locate(&fixture);
    let late = spawn(deliver(
        "one".into(),
        move || {
            waiting.recv().unwrap();
            ready()
        },
        |store| store.add_dataset("Late"),
    ));
    switch(&fixture.settings(), "two");
    // The newer request finishes first.
    run(&fixture, "two", |store| store.create()).unwrap();
    resume.send(()).unwrap();
    let failure = block_on(late).unwrap().unwrap_err();
    assert_eq!(failure.workspace, "one");
    assert_eq!(failure.code, Code::WorkspaceChanged);

    let count = |store: &Store<'_>| {
        store
            .read(|db| {
                db.query_row("SELECT COUNT(*) FROM datasets", [], |row| {
                    row.get::<_, i64>(0)
                })
            })
            .map(Option::unwrap)
    };
    assert_eq!(run::<i64>(&fixture, "two", count).unwrap().value, 0);
    switch(&fixture.settings(), "one");
    assert_eq!(run::<i64>(&fixture, "one", count).unwrap().value, 0);
}

#[test]
fn switching_away_and_back_withholds_the_earlier_answer() {
    let fixture = Fixture::new();
    run(&fixture, "one", |store| store.create()).unwrap();
    let other = fixture.settings();
    let late = run(&fixture, "one", move |store| {
        store
            .read(|_| {
                switch(&other, "two");
                switch(&other, "one");
                Ok(true)
            })
            .map(Option::unwrap)
    });
    assert_eq!(code(late), Code::WorkspaceChanged);
    assert!(run(&fixture, "one", |store| store.status()).unwrap().value);
}

#[test]
fn storage_failures_have_stable_codes() {
    let fixture = Fixture::new();
    let status = || run(&fixture, "one", |store| store.status());
    let create = || run(&fixture, "one", |store| store.create());
    let add = |name: &'static str| run(&fixture, "one", move |store| store.add_dataset(name));
    let backup = |path: PathBuf| run(&fixture, "one", move |store| store.backup(&path));
    let restore = |path: PathBuf| run(&fixture, "one", move |store| store.restore(&path, None));
    let snapshot = fixture.0.join("backup.sqlite");

    assert_eq!(code(add("Too early")), Code::NoTree);
    assert_eq!(code(backup(snapshot.clone())), Code::NoTree);
    assert_eq!(code(restore(snapshot.clone())), Code::InvalidSnapshot);
    create().unwrap();
    assert_eq!(code(add("  ")), Code::InvalidRecord);
    let person = run(&fixture, "one", |store| store.add_person("missing", "A"));
    assert_eq!(code(person), Code::InvalidRecord);

    let beside = fixture.0.join("pending.sqlite");
    fs::write(sidecar(&beside, "-journal"), b"pending").unwrap();
    assert_eq!(code(backup(beside)), Code::DestinationUnavailable);
    let nowhere = fixture.0.join("missing").join("backup.sqlite");
    assert_eq!(code(backup(nowhere)), Code::DestinationUnavailable);
    backup(snapshot.clone()).unwrap();
    assert_eq!(code(backup(snapshot.clone())), Code::DestinationUnavailable);
    assert_eq!(code(restore(snapshot.clone())), Code::TreeExists);

    let settings = fixture.settings();
    let live = Store::new(&fixture.root(), &settings, "one").path();
    let db = Connection::open(&live).unwrap();
    db.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
        .unwrap();
    assert_eq!(code(status()), Code::NewerDatabase);
    drop(db);
    fs::write(&live, vec![b'x'; 8192]).unwrap();
    assert_eq!(code(status()), Code::UnreadableDatabase);
    fs::remove_file(&live).unwrap();

    let pending = sidecar(&live, "-journal");
    fs::write(&pending, b"pending").unwrap();
    assert_eq!(code(status()), Code::RecoveryFiles);
    assert_eq!(code(create()), Code::RecoveryFiles);
    fs::remove_file(pending).unwrap();
    restore(snapshot).unwrap();
    assert!(status().unwrap().value);

    switch(&settings, "");
    assert_eq!(code(status()), Code::WorkspaceUnavailable);
}

#[test]
fn a_locked_database_is_reported_as_busy() {
    let fixture = Fixture::new();
    run(&fixture, "one", |store| store.create()).unwrap();
    let other = fixture.settings();
    let writer = Transaction::new_unchecked(&other, TransactionBehavior::Immediate).unwrap();
    let (root, settings) = (fixture.root(), fixture.settings());
    settings.busy_timeout(Duration::ZERO).unwrap();
    let blocked = block_on(deliver(
        "one".into(),
        move || Ok((root, settings)),
        |store| store.add_dataset("Blocked"),
    ));
    assert_eq!(code(blocked), Code::Busy);
    writer.rollback().unwrap();
    run(&fixture, "one", |store| store.add_dataset("Fresh")).unwrap();
    // The shared settings helper reports the same condition as text.
    assert_eq!(Error::from("database is locked".to_string()), Error::BUSY);
}

#[test]
fn failures_never_carry_a_local_path() {
    let fixture = Fixture::new();
    // SQLite names the file it could not open.
    let raw = Connection::open_with_flags(
        fixture.0.join("missing").join("settings.sqlite"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap_err();
    assert!(raw.to_string().contains("settings.sqlite"), "{raw}");
    let failure = block_on(deliver::<()>(
        "one".into(),
        move || Err(raw.into()),
        |store| store.create(),
    ))
    .unwrap_err();
    assert_eq!(
        serde_json::to_value(failure).unwrap(),
        serde_json::json!({
            "workspace": "one",
            "code": "failed",
            "message": "Family Tree could not finish this request."
        })
    );
    // A worker that stops unexpectedly still answers for its workspace.
    let stopped = run::<()>(&fixture, "one", |_| panic!("synthetic"));
    assert_eq!(
        stopped.unwrap_err(),
        Failure {
            workspace: "one".into(),
            code: Code::Failed,
            message: Error::FAILED.message,
        }
    );
    assert_eq!(
        absolute("backup.sqlite", Error::DESTINATION).unwrap_err(),
        Error::DESTINATION
    );
    assert_eq!(absolute("", REJECTED).unwrap_err(), REJECTED);
    assert!(absolute(fixture.0.to_str().unwrap(), REJECTED).is_ok());
}
