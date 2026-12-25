//! Other programs interfere with backups and restores. All people and files are invented.
use super::{
    commands::deliver,
    sealed::{
        fault::{during, Refuse},
        pin,
    },
    snapshot::{self, Source},
    store::Store,
    store_tests::{sidecar, Fixture},
    tests::{admit, switch},
    *,
};
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
};

const OTHER: &[u8] = b"someone else's work";
const CRASH: &str = "OPENPHOTO_FAMILY_CRASH_FIXTURE";
const EXIT: i32 = 88;

/// A backup that `owner` saved, holding one family.
fn saved_by(fixture: &Fixture, owner: &str, family: &str, file: &str) -> PathBuf {
    let settings = fixture.settings();
    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db, &admit(&settings)).unwrap();
    create_dataset(&mut db, &admit(&settings), family).unwrap();
    let path = fixture.0.join(file);
    snapshot::backup(&db, &admit(&settings), &path).unwrap();
    Connection::open(&path)
        .unwrap()
        .execute("UPDATE family_owner SET workspace_id=?1", [owner])
        .unwrap();
    path
}
fn families(path: &Path) -> Vec<String> {
    let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    check_integrity(&db).unwrap();
    let mut rows = db.prepare("SELECT name FROM datasets ORDER BY 1").unwrap();
    let names = rows.query_map([], |row| row.get(0)).unwrap();
    names.collect::<rusqlite::Result<_>>().unwrap()
}
fn staged(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            let name = path.file_name().unwrap().to_str().unwrap();
            name.starts_with(".openphoto-") && name.ends_with(".tmp")
        })
        .collect()
}
fn files(folder: &Path) -> usize {
    fs::read_dir(folder).unwrap().count()
}

#[test]
fn a_backup_that_was_replaced_after_the_review_needs_a_new_one() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    let chosen = saved_by(&fixture, "lost-pc", "Reviewed", "chosen.sqlite");
    let reviewed = fs::read(&chosen).unwrap();
    let review = store.restore(&chosen, None).unwrap().value.unwrap();
    let confirm = || store.restore(&chosen, Some(&review.fingerprint));

    // Another family from elsewhere, one of this workspace, and an edit that keeps the size.
    let elsewhere = saved_by(&fixture, "lost-pc", "Replaced", "elsewhere.sqlite");
    let own = saved_by(&fixture, "one", "Own", "own.sqlite");
    let edited = fixture.0.join("edited.sqlite");
    fs::write(&edited, &reviewed).unwrap();
    Connection::open(&edited)
        .unwrap()
        .execute("UPDATE datasets SET name='Rewritten' WHERE 1", [])
        .unwrap();
    for replacement in [elsewhere, own, edited] {
        assert_eq!(
            fs::metadata(&replacement).unwrap().len(),
            reviewed.len() as u64
        );
        fs::rename(&replacement, &chosen).unwrap();
        assert_eq!(confirm().unwrap_err(), snapshot::DIFFERENT);
        assert!(!store.path().exists());
        assert_eq!(files(&root), 0);
    }
    let fresh = store.restore(&chosen, None).unwrap().value.unwrap();
    assert_ne!(fresh, review);
    // The reviewed content is accepted again, under any name.
    fs::write(&chosen, &reviewed).unwrap();
    assert_eq!(confirm().unwrap().value, None);
    assert_eq!(families(&store.path()), ["Reviewed"]);
    assert_eq!(fs::read(&chosen).unwrap(), reviewed);
}

#[test]
fn a_review_counts_only_in_the_workspace_that_asked() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let chosen = saved_by(&fixture, "lost-pc", "Reviewed", "chosen.sqlite");
    let one = Store::new(&root, &settings, "one");
    let review = one.restore(&chosen, None).unwrap().value.unwrap();
    switch(&settings, "two");
    let two = Store::new(&root, &settings, "two");
    let error = two.restore(&chosen, Some(&review.fingerprint)).unwrap_err();
    assert_eq!(error, snapshot::DIFFERENT);
    let late = one.restore(&chosen, Some(&review.fingerprint)).unwrap_err();
    assert_eq!(late.code, Code::WorkspaceChanged);
    assert_eq!(files(&root), 0);

    // Even a switch away and back stops a restore that already started.
    let scope = admit(&settings);
    let source = Source::open(&chosen, &scope).unwrap();
    let review = source.review(&scope).unwrap();
    let other = fixture.settings();
    switch(&other, "one");
    switch(&other, "two");
    let output = fixture.0.join("late.sqlite");
    let late = source.stage(&scope, &output, Some(&review.fingerprint));
    assert_eq!(late.err().unwrap().code, Code::WorkspaceChanged);
    assert!(!output.exists() && staged(&fixture.0).is_empty());
}

#[test]
fn a_foreign_backup_is_never_taken_without_a_confirmation() {
    let fixture = Fixture::new();
    let settings = fixture.settings();
    let scope = admit(&settings);
    let chosen = saved_by(&fixture, "lost-pc", "Foreign", "chosen.sqlite");
    let output = fixture.0.join("output.sqlite");
    for reviewed in [None, Some(""), Some("0")] {
        let source = Source::open(&chosen, &scope).unwrap();
        assert!(source.stage(&scope, &output, reviewed).is_err());
    }
    assert!(!output.exists());
    let reply = tauri::async_runtime::block_on(deliver(
        "one".into(),
        {
            let location = (fixture.root(), fixture.settings());
            move || Ok(location)
        },
        move |store| store.restore(&chosen, None),
    ));
    let reply = serde_json::to_value(reply.unwrap()).unwrap();
    // Nothing about the family or the file, only what the confirmation has to repeat.
    assert_eq!(reply["value"].as_object().unwrap().len(), 1);
    assert_eq!(reply["value"]["fingerprint"].as_str().unwrap().len(), 64);
}

#[test]
fn a_restore_uses_the_content_it_checked_not_the_file_that_is_there_later() {
    let fixture = Fixture::new();
    let settings = fixture.settings();
    let scope = admit(&settings);
    let chosen = saved_by(&fixture, "lost-pc", "Checked", "chosen.sqlite");
    let source = Source::open(&chosen, &scope).unwrap();
    fs::write(&chosen, OTHER).unwrap();
    let output = fixture.0.join("restored.sqlite");
    let fingerprint = source.review(&scope).unwrap().fingerprint;
    let pending = source.stage(&scope, &output, Some(&fingerprint)).unwrap();
    pending.publish().unwrap();
    assert_eq!(families(&output), ["Checked"]);
    assert_eq!(fs::read(&chosen).unwrap(), OTHER);
}

#[test]
fn a_backup_that_is_being_written_or_is_too_large_is_refused() {
    let fixture = Fixture::new();
    let settings = fixture.settings();
    let scope = admit(&settings);
    let chosen = saved_by(&fixture, "one", "Own", "chosen.sqlite");
    let writer = OpenOptions::new().write(true).open(&chosen).unwrap();
    assert_eq!(Source::open(&chosen, &scope).err(), Some(Error::BUSY));
    drop(writer);
    let size = fs::metadata(&chosen).unwrap().len();
    assert!(Source::read(&chosen, &scope, size).is_ok());
    let error = Source::read(&chosen, &scope, size - 1).err().unwrap();
    assert!(error.message.contains("1 GB"));
}

#[test]
fn nothing_can_reach_a_staged_copy_before_it_is_published() {
    let fixture = Fixture::new();
    let settings = fixture.settings();
    let scope = admit(&settings);
    let chosen = saved_by(&fixture, "one", "Own", "chosen.sqlite");
    let folder = fixture.0.join("outbox");
    fs::create_dir(&folder).unwrap();
    let planted = fixture.0.join("planted.sqlite");
    fs::write(&planted, OTHER).unwrap();
    let output = folder.join("restored.sqlite");
    for cancel in [true, false] {
        let pending = snapshot::stage_restore(&chosen, &scope, &output).unwrap();
        let staging = staged(&folder).pop().unwrap();
        let refused = [
            fs::rename(&staging, folder.join("aside.sqlite")).is_err(),
            fs::rename(&planted, &staging).is_err(),
            fs::remove_file(&staging).is_err(),
            fs::hard_link(&staging, folder.join("linked.sqlite")).is_err(),
            fs::read(&staging).is_err(),
            OpenOptions::new().write(true).open(&staging).is_err(),
            fs::rename(&folder, fixture.0.join("moved")).is_err(),
        ];
        assert_eq!(refused, [true; 7]);
        if cancel {
            drop(pending);
            assert_eq!(files(&folder), 0);
        } else {
            pending.publish().unwrap();
        }
    }
    assert_eq!(files(&folder), 1);
    assert_eq!(families(&output), ["Own"]);
    assert_eq!(fs::read(&planted).unwrap(), OTHER);
}

#[test]
fn a_file_or_recovery_file_that_takes_the_destination_is_kept() {
    let fixture = Fixture::new();
    let settings = fixture.settings();
    let scope = admit(&settings);
    let chosen = saved_by(&fixture, "one", "Own", "chosen.sqlite");
    let folder = fixture.0.join("outbox");
    fs::create_dir(&folder).unwrap();
    let output = folder.join("restored.sqlite");
    for taken in [output.clone(), sidecar(&output, "-journal")] {
        let pending = snapshot::stage_restore(&chosen, &scope, &output).unwrap();
        fs::write(&taken, OTHER).unwrap();
        assert!(pending.publish().is_err());
        assert_eq!(fs::read(&taken).unwrap(), OTHER);
        assert_eq!(files(&folder), 1);
        fs::remove_file(taken).unwrap();
    }
}

#[test]
fn a_published_copy_is_an_ordinary_file_that_the_app_leaves_alone() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    store.create().unwrap();
    let dataset = store.add_dataset("Kept").unwrap().value;
    let marker = "Deleted wording that must not travel";
    store.add_person(&dataset, marker).unwrap();
    Connection::open(store.path())
        .unwrap()
        .execute("DELETE FROM persons", [])
        .unwrap();
    let output = fixture.0.join("backup.sqlite");
    store.backup(&output).unwrap();
    let bytes = fs::read(&output).unwrap();
    // SQLite keeps deleted text in the live file. The backup leaves it out.
    let holds = |bytes: &[u8]| {
        bytes
            .windows(marker.len())
            .any(|at| at == marker.as_bytes())
    };
    assert!(holds(&fs::read(store.path()).unwrap()));
    assert!(!holds(&bytes));
    let moved = fixture.0.join("moved.sqlite");
    fs::rename(&output, &moved).unwrap();
    assert_eq!(families(&moved), ["Kept"]);
    assert!(staged(&fixture.0).is_empty() && staged(&root).is_empty());
    // It goes back and forth without a loss.
    fs::remove_file(store.path()).unwrap();
    assert_eq!(store.restore(&moved, None).unwrap().value, None);
    assert_eq!(families(&store.path()), ["Kept"]);
    assert_eq!(fs::read(&moved).unwrap(), bytes);
}

#[test]
fn a_copy_that_windows_would_still_delete_is_not_reported_as_saved() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    let failing = |work: &dyn Fn() -> Result<(), Error>| during(Refuse::Clearing, work);

    assert_eq!(failing(&|| store.create().map(drop)), Err(Error::FAILED));
    assert_eq!(files(&root), 0);
    store.create().unwrap();
    store.add_dataset("Kept").unwrap();
    let live = fs::read(store.path()).unwrap();

    let outbox = fixture.0.join("outbox");
    fs::create_dir(&outbox).unwrap();
    let output = outbox.join("backup.sqlite");
    let backup = || store.backup(&output).map(drop);
    assert_eq!(failing(&backup), Err(Error::DESTINATION));
    assert_eq!(files(&outbox), 0);
    assert_eq!(fs::read(store.path()).unwrap(), live);
    // The same name works once the drive accepts it, and is then safe from a later failure.
    backup().unwrap();
    let saved = fs::read(&output).unwrap();
    assert_eq!(failing(&backup), Err(Error::DESTINATION));
    assert_eq!(files(&outbox), 1);
    assert_eq!(fs::read(&output).unwrap(), saved);

    // A restore of an own backup, and of a reviewed one from elsewhere.
    fs::remove_file(store.path()).unwrap();
    let foreign = saved_by(&fixture, "lost-pc", "Reviewed", "foreign.sqlite");
    let review = store.restore(&foreign, None).unwrap().value.unwrap();
    for (chosen, reviewed, family) in [
        (&output, None, "Kept"),
        (&foreign, Some(review.fingerprint.as_str()), "Reviewed"),
    ] {
        let before = fs::read(chosen).unwrap();
        let restore = || store.restore(chosen, reviewed).map(drop);
        assert_eq!(failing(&restore), Err(Error::FAILED));
        assert_eq!(files(&root), 0);
        restore().unwrap();
        assert_eq!(families(&store.path()), [family]);
        assert_eq!(fs::read(chosen).unwrap(), before);
        fs::remove_file(store.path()).unwrap();
    }
}

#[test]
fn a_drive_that_never_took_the_deletion_can_still_hold_a_backup() {
    let fixture = Fixture::new();
    let settings = fixture.settings();
    let scope = admit(&settings);
    let chosen = saved_by(&fixture, "one", "Own", "chosen.sqlite");
    let folder = fixture.0.join("outbox");
    fs::create_dir(&folder).unwrap();
    for (index, refused) in [Refuse::Setting, Refuse::Both].into_iter().enumerate() {
        let output = folder.join(format!("restored-{index}.sqlite"));
        during(refused, || snapshot::restore(&chosen, &scope, &output)).unwrap();
        // Every handle is closed by now, so a pending deletion would have happened.
        assert_eq!(families(&output), ["Own"]);
        assert_eq!(files(&folder), index + 1);
    }

    // A name that was just taken is kept. The unpublished copy cannot be deleted here, so it
    // stays without its content.
    let taken = folder.join("taken.sqlite");
    let failed = during(Refuse::Both, || {
        let pending = snapshot::stage_restore(&chosen, &scope, &taken).unwrap();
        fs::write(&taken, OTHER).unwrap();
        pending.publish()
    });
    assert_eq!(failed, Err(Error::DESTINATION));
    assert_eq!(fs::read(&taken).unwrap(), OTHER);
    let left = staged(&folder);
    assert_eq!((left.len(), files(&folder)), (1, 4));
    assert_eq!(fs::metadata(&left[0]).unwrap().len(), 0);
}

#[test]
fn the_tree_folder_cannot_be_swapped_while_a_tree_is_added() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    fs::create_dir(&root).unwrap();
    let held = pin(&root).unwrap();
    let aside = fixture.0.join("aside");
    assert!(fs::rename(&root, &aside).is_err());
    assert!(fs::remove_dir(&root).is_err());
    // Two windows can hold it, and a tree can be added meanwhile.
    Store::new(&root, &settings, "one").create().unwrap();
    drop(held);

    fs::rename(&root, &aside).unwrap();
    let linked = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([&root, &aside])
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(linked.success());
    assert!(pin(&root).is_none());
    switch(&settings, "two");
    assert!(Store::new(&root, &settings, "two").create().is_err());
    assert_eq!(files(&aside), 1);
    fs::remove_dir(&root).unwrap();
}

/// Another program goes for every staging file it can see. Who wins varies, so this checks
/// what must hold either way.
#[test]
fn copies_under_attack_are_complete_or_absent() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    fs::create_dir(&root).unwrap();
    let outbox = fixture.0.join("outbox");
    fs::create_dir(&outbox).unwrap();
    let chosen = saved_by(&fixture, "lost-pc", "Attacked", "chosen.sqlite");
    let review = store.restore(&chosen, None).unwrap().value.unwrap();
    let stop = AtomicBool::new(false);
    let (planted, seen) = thread::scope(|threads| {
        let attacker = threads.spawn(|| {
            let (mut planted, mut seen) = (vec![], HashSet::new());
            while !stop.load(Ordering::Relaxed) {
                for folder in [&root, &outbox] {
                    for staging in staged(folder) {
                        if planted.contains(&staging) {
                            continue;
                        }
                        let _ = fs::rename(&staging, folder.join("stolen.sqlite"));
                        let _ = fs::remove_file(&staging);
                        if let Ok(mut file) = OpenOptions::new().write(true).open(&staging) {
                            file.write_all(OTHER).unwrap();
                        }
                        // Take the name as soon as it is free.
                        if let Ok(mut file) = File::create_new(&staging) {
                            file.write_all(OTHER).unwrap();
                            planted.push(staging.clone());
                        }
                        seen.insert(staging);
                    }
                }
            }
            (planted, seen.len())
        });
        for index in 0..20 {
            let restored = store.restore(&chosen, Some(&review.fingerprint));
            assert_eq!(restored.unwrap().value, None);
            assert_eq!(families(&store.path()), ["Attacked"]);
            let output = outbox.join(format!("backup-{index}.sqlite"));
            store.backup(&output).unwrap();
            assert_eq!(families(&output), ["Attacked"]);
            fs::remove_file(store.path()).unwrap();
        }
        stop.store(true, Ordering::Relaxed);
        attacker.join().unwrap()
    });
    println!("the other program saw {seen} staging files");
    for path in &planted {
        assert_eq!(fs::read(path).unwrap(), OTHER);
    }
    assert_eq!(files(&root) + files(&outbox), 20 + planted.len());
}

/// Runs only as the child process of the next test.
#[test]
fn instance_that_crashes() {
    let Some(folder) = std::env::var_os(CRASH).map(PathBuf::from) else {
        return;
    };
    let settings = Connection::open(folder.join("settings.sqlite")).unwrap();
    let scope = admit(&settings);
    let output = folder.join("outbox").join("restored.sqlite");
    let _pending = snapshot::stage_restore(&folder.join("chosen.sqlite"), &scope, &output).unwrap();
    assert_eq!(staged(output.parent().unwrap()).len(), 1);
    std::process::exit(EXIT);
}

#[test]
fn a_crash_leaves_no_family_details_beside_the_destination() {
    let fixture = Fixture::new();
    let chosen = saved_by(&fixture, "one", "Own", "chosen.sqlite");
    let before = fs::read(&chosen).unwrap();
    let outbox = fixture.0.join("outbox");
    fs::create_dir(&outbox).unwrap();
    // Not made by this process, so it stays whatever it is called.
    let unrelated = outbox.join(".openphoto-family-1-2-3.tmp");
    fs::write(&unrelated, OTHER).unwrap();
    fs::rename(&unrelated, fixture.0.join("kept.tmp")).unwrap();
    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "family_tree::backup_integrity_tests::instance_that_crashes",
        ])
        .env(CRASH, &fixture.0)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(EXIT));
    assert_eq!(files(&outbox), 0);
    // A lookalike from an earlier time is not cleaned up by a later backup.
    fs::rename(fixture.0.join("kept.tmp"), &unrelated).unwrap();
    let settings = fixture.settings();
    let output = outbox.join("restored.sqlite");
    snapshot::restore(&chosen, &admit(&settings), &output).unwrap();
    assert_eq!(fs::read(&unrelated).unwrap(), OTHER);
    assert_eq!(fs::read(&chosen).unwrap(), before);
}
