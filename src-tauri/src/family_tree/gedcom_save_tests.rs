//! Another program interferes with a GEDCOM export. All people and files here are invented.
use super::{
    gedcom_export::{publish, save, stage},
    profile_tests::Family,
    tests::{admit, switch},
    *,
};
use crate::{
    export_records::{recover, Owned},
    safe_output::StagedOutput,
};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Instant,
};

const OTHER: &[u8] = b"someone else's work";
const TEXT: &str = "0 HEAD\r\n1 GEDC\r\n2 VERS 5.5.1\r\n1 CHAR UTF-8\r\n0 @I1@ INDI\r\n1 NAME Avery Example\r\n1 NOTE Invented secret\r\n0 TRLR\r\n";
const NAME: &str = "Avery Example family.ged";
const CRASH: &str = "OPENPHOTO_GEDCOM_CRASH_FIXTURE";
const EXIT: i32 = 87;

struct Outbox {
    family: Family,
    folder: PathBuf,
    records: PathBuf,
    destination: PathBuf,
}
impl Outbox {
    fn new() -> Self {
        let family = Family::new();
        let folder = family.fixture.0.join("outbox");
        fs::create_dir(&folder).unwrap();
        Self {
            records: records(&family.fixture.0),
            destination: folder.join(NAME),
            folder,
            family,
        }
    }
    /// As the desktop app stages an export, with records in this fixture.
    fn stage(&self) -> (StagedOutput, PathBuf) {
        let staged = stage(TEXT, || {
            StagedOutput::new_recorded(&self.destination, Some(&self.records))
        })
        .unwrap();
        let path = staged.temporary_path().to_owned();
        (staged, path)
    }
    /// As on a drive that cannot prove which file is which.
    fn stage_unproven(&self) -> (StagedOutput, PathBuf) {
        let hold = |_: &File| Owned::Unproven(None);
        let staged = stage(TEXT, || {
            StagedOutput::new_held(&self.destination, Some(&self.records), hold)
        })
        .unwrap();
        let path = staged.temporary_path().to_owned();
        (staged, path)
    }
    /// Run the production save and stop it after staging, at the final workspace check.
    /// `during` gets the staging file, then `end` finishes the other window's settings change.
    fn save(&self, during: impl FnOnce(&Path), end: impl FnOnce(&Connection)) -> Result<(), Error> {
        let other = self.family.fixture.settings();
        other.execute_batch("BEGIN IMMEDIATE").unwrap();
        let (fixture, destination) = (&self.family.fixture, &self.destination);
        thread::scope(|threads| {
            let saving = threads.spawn(move || {
                let settings = fixture.settings();
                let scope = admit(&settings);
                save(TEXT, &scope, destination)
            });
            let started = Instant::now();
            let staging = loop {
                let complete = self.staged().into_iter().find(|path| {
                    fs::metadata(path).is_ok_and(|file| file.len() == TEXT.len() as u64)
                });
                if let Some(path) = complete {
                    break path;
                }
                assert!(
                    started.elapsed() < Duration::from_secs(30),
                    "nothing was staged"
                );
                thread::sleep(Duration::from_millis(1));
            };
            during(&staging);
            end(&other);
            saving.join().unwrap()
        })
    }
    fn staged(&self) -> Vec<PathBuf> {
        staged(&self.folder)
    }
    fn files(&self) -> usize {
        fs::read_dir(&self.folder).unwrap().count()
    }
    fn recorded(&self) -> usize {
        fs::read_dir(&self.records).map_or(0, Iterator::count)
    }
}
fn records(fixture: &Path) -> PathBuf {
    fixture.join("app-data").join("records")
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
fn resume(other: &Connection) {
    other.execute_batch("ROLLBACK").unwrap();
}

#[test]
fn nothing_can_replace_an_export_while_it_waits_to_be_published() {
    let outbox = Outbox::new();
    let planted = outbox.family.fixture.0.join("planted.ged");
    fs::write(&planted, OTHER).unwrap();
    let attack = |staging: &Path| {
        let moved = fs::rename(staging, outbox.folder.join("aside.ged"));
        let replaced = fs::rename(&planted, staging);
        let removed = fs::remove_file(staging);
        let folder = fs::rename(&outbox.folder, outbox.family.fixture.0.join("aside"));
        let refused = [moved, replaced, removed, folder].map(|result| result.is_err());
        assert_eq!(refused, [true; 4]);
    };
    outbox.save(attack, resume).unwrap();
    assert_eq!(fs::read(&outbox.destination).unwrap(), TEXT.as_bytes());
    assert_eq!(fs::read(&planted).unwrap(), OTHER);
    assert_eq!(outbox.files(), 1);
}

#[test]
fn a_workspace_change_during_the_export_leaves_nothing_behind() {
    let outbox = Outbox::new();
    let error = outbox
        .save(
            |_| {},
            |other| {
                switch(other, "two");
                other.execute_batch("COMMIT").unwrap();
            },
        )
        .unwrap_err();
    assert_eq!(error, Error::CHANGED);
    assert_eq!(outbox.files(), 0);
}

#[test]
fn a_file_that_takes_the_chosen_name_during_the_export_is_kept() {
    let outbox = Outbox::new();
    let error = outbox
        .save(|_| fs::write(&outbox.destination, OTHER).unwrap(), resume)
        .unwrap_err();
    assert_eq!(error.code, Code::DestinationUnavailable);
    assert_eq!(fs::read(&outbox.destination).unwrap(), OTHER);
    assert_eq!(outbox.files(), 1);
}

/// The staging handle has to close before Windows can rename the file. Close it early to
/// reach that moment.
#[test]
fn a_replacement_is_neither_published_nor_deleted() {
    for proven in [true, false] {
        for cancel in [false, true] {
            let outbox = Outbox::new();
            let settings = outbox.family.fixture.settings();
            let scope = admit(&settings);
            let (mut staged, staging) = if proven {
                outbox.stage()
            } else {
                outbox.stage_unproven()
            };
            staged.verify_closed(|_| Ok(())).unwrap();
            let aside = outbox.folder.join("aside.ged");
            fs::rename(&staging, &aside).unwrap();
            // The same size, so only the file itself differs.
            let replacement = vec![b'x'; TEXT.len()];
            fs::write(&staging, &replacement).unwrap();
            let expected = if cancel {
                switch(&outbox.family.fixture.settings(), "two");
                Code::WorkspaceChanged
            } else {
                Code::DestinationUnavailable
            };
            let error = publish(staged, &scope).unwrap_err();
            assert_eq!(error.code, expected);
            for _ in 0..2 {
                recover(&outbox.records, &outbox.folder, Duration::ZERO);
            }
            assert_eq!(fs::read(&staging).unwrap(), replacement);
            assert_eq!(fs::read(&aside).unwrap(), TEXT.as_bytes());
            assert_eq!((outbox.files(), outbox.recorded()), (2, 0));
        }
    }
}

#[test]
fn cancelling_removes_the_text_and_its_record() {
    let outbox = Outbox::new();
    let (staged, staging) = outbox.stage();
    assert_eq!(fs::read(&staging).unwrap(), TEXT.as_bytes());
    assert_eq!((outbox.files(), outbox.recorded()), (1, 1));
    drop(staged);
    assert_eq!((outbox.files(), outbox.recorded()), (0, 0));
    // Without proof the file is not deleted by its name, but it holds no family details.
    let (staged, staging) = outbox.stage_unproven();
    drop(staged);
    assert_eq!(fs::read(staging).unwrap(), b"");
    assert_eq!((outbox.files(), outbox.recorded()), (1, 0));
}

#[test]
fn an_ordinary_export_leaves_only_the_finished_file() {
    for proven in [true, false] {
        let outbox = Outbox::new();
        let settings = outbox.family.fixture.settings();
        let (staged, _) = if proven {
            outbox.stage()
        } else {
            outbox.stage_unproven()
        };
        publish(staged, &admit(&settings)).unwrap();
        assert_eq!(fs::read(&outbox.destination).unwrap(), TEXT.as_bytes());
        assert_eq!((outbox.files(), outbox.recorded()), (1, 0));
    }
}

/// Real exports of a generated family against a program that replaces every staging file it
/// can. Who wins varies, so this checks what must hold either way.
#[test]
fn exports_under_attack_are_complete_or_absent() {
    let outbox = Outbox::new();
    let family = &outbox.family;
    family.person("Avery Example");
    let expected = family.fixture.0.join("expected.ged");
    family
        .with(|store| store.export_gedcom(&family.dataset, &expected, false))
        .unwrap();
    let expected = fs::read(expected).unwrap();
    let (stop, folder) = (AtomicBool::new(false), &outbox.folder);
    let (saved, planted) = thread::scope(|threads| {
        let attacker = threads.spawn(|| {
            let (mut seen, mut planted) = (HashSet::new(), 0);
            while !stop.load(Ordering::Relaxed) {
                for staging in staged(folder) {
                    let aside = folder.join(format!("aside-{}.ged", seen.len()));
                    if seen.contains(&staging) || fs::rename(&staging, aside).is_err() {
                        continue;
                    }
                    if let Ok(mut file) = File::create_new(&staging) {
                        file.write_all(OTHER).unwrap();
                        planted += 1;
                    }
                    seen.insert(staging);
                }
            }
            planted
        });
        let saved: Vec<_> = (0..20)
            .map(|index| {
                let path = folder.join(format!("export-{index}.ged"));
                let result =
                    family.with(|store| store.export_gedcom(&family.dataset, &path, false));
                (path, result.map(|_| ()))
            })
            .collect();
        stop.store(true, Ordering::Relaxed);
        (saved, attacker.join().unwrap())
    });
    let mut finished = 0;
    for (path, result) in saved {
        match result {
            Ok(()) => finished += 1,
            Err(error) => {
                assert_eq!(error.code, Code::DestinationUnavailable);
                assert!(!path.exists());
            }
        }
    }
    // The other program may still move a finished export, so count complete files by content.
    let (mut complete, mut kept) = (0, 0);
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let content = fs::read(&path).unwrap();
        if content == expected {
            complete += 1;
        } else {
            assert_eq!(content, OTHER, "an export was cut short");
            assert!(
                staged(folder).contains(&path),
                "a replacement was published"
            );
            kept += 1;
        }
    }
    assert!(complete >= finished);
    assert_eq!(kept, planted);
}

/// Runs only as the child process of the next test.
#[test]
fn instance_that_crashes() {
    let Some(fixture) = std::env::var_os(CRASH).map(PathBuf::from) else {
        return;
    };
    let destination = fixture.join("outbox").join(NAME);
    let _staged = stage(TEXT, || {
        StagedOutput::new_recorded(&destination, Some(&records(&fixture)))
    })
    .unwrap();
    std::process::exit(EXIT);
}

#[test]
fn a_crash_leaves_a_record_without_family_details_and_a_later_export_cleans_up() {
    let outbox = Outbox::new();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "family_tree::gedcom_save_tests::instance_that_crashes",
        ])
        .env(CRASH, &outbox.family.fixture.0)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(EXIT));
    let left = outbox.staged();
    assert_eq!((left.len(), outbox.files(), outbox.recorded()), (1, 1, 1));
    let record = fs::read_dir(&outbox.records)
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let staging = left[0].file_name().unwrap().to_str().unwrap();
    assert_eq!(
        record.file_name().to_str().unwrap(),
        format!("{staging}.json")
    );
    // Exactly the generated name, two file identities and times. Nothing from the family, the
    // chosen filename, the folder or the workspace.
    let content: serde_json::Value =
        serde_json::from_slice(&fs::read(record.path()).unwrap()).unwrap();
    let mut keys: Vec<_> = content.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(
        keys,
        ["created", "file", "folder", "found", "name", "version"]
    );
    assert_eq!(content["name"], staging);
    assert!(content["created"].is_i64() && content["found"].is_null() && content["version"] == 1);
    for part in ["file", "folder"] {
        let identity = content[part].as_object().unwrap();
        assert_eq!(identity.len(), 2);
        assert!(identity["volume"].is_u64());
        let bytes = identity["file"].as_array().unwrap();
        assert!(bytes.len() == 16 && bytes.iter().all(serde_json::Value::is_u64));
    }
    for _ in 0..2 {
        recover(&outbox.records, &outbox.folder, Duration::ZERO);
    }
    assert_eq!((outbox.files(), outbox.recorded()), (0, 0));
}
