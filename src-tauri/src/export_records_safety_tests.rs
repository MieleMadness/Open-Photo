//! Attempts to make cleanup delete something it cannot prove, with real separate processes.
use super::*;
use crate::safe_output::StagedOutput;
use std::{
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        Barrier,
    },
    time::Instant,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_NORMAL, FILE_WRITE_ATTRIBUTES};

const WORKER: &str = "export_records::safety_tests::instance_worker";
const FIXTURE: &str = "OPEN_PHOTO_EXPORT_SAFETY_FIXTURE";
const ROLE: &str = "OPEN_PHOTO_EXPORT_SAFETY_ROLE";
const MARKER: &str = "synthetic-export-safety-fixture";
const EXIT: i32 = 87;
const LIMIT: Duration = Duration::from_secs(30);
const HOUR: Duration = Duration::from_secs(60 * 60);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
static NEXT: AtomicU64 = AtomicU64::new(1);

struct Fixture {
    base: PathBuf,
    folder: PathBuf,
    records: PathBuf,
}
impl Fixture {
    fn at(base: PathBuf) -> Self {
        Self {
            folder: base.join("exports"),
            records: base.join("app-data").join("records"),
            base,
        }
    }
    fn new() -> Self {
        let base = std::env::temp_dir().join(format!(
            "openphoto-export-safety-{}",
            crate::video_project::id()
        ));
        fs::create_dir(&base).unwrap();
        fs::write(base.join(MARKER), b"").unwrap();
        let fixture = Self::at(fs::canonicalize(base).unwrap());
        fs::create_dir(&fixture.folder).unwrap();
        fixture
    }
    fn output(&self, name: &str) -> StagedOutput {
        StagedOutput::new_recorded(&self.folder.join(name), Some(&self.records)).unwrap()
    }
    /// A generated name that is unused in this fixture.
    fn staging_path(&self) -> PathBuf {
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        self.folder
            .join(format!(".openphoto-1-1798000000000000000-{next}.tmp"))
    }
    /// A valid abandoned export: a closed file with a closed record.
    fn abandon(&self) -> PathBuf {
        let path = self.staging_path();
        let mut file = File::create_new(&path).unwrap();
        drop(Record::create(&self.records, &self.folder, &path, &file).unwrap());
        file.write_all(b"partial export").unwrap();
        path
    }
    /// Two later exports without a quiet period: one finds the file, the next may remove it.
    fn recover(&self) {
        for _ in 0..2 {
            recover(&self.records, &self.folder, Duration::ZERO);
        }
    }
    /// Let a later export find these files. The period is too long for any deletion.
    fn sight(&self, paths: &[&Path]) {
        assert!(wait_for(|| {
            recover(&self.records, &self.folder, 10 * EXPIRES);
            paths.iter().all(|path| self.entry(path).found.is_some())
        }));
    }
    /// An abandoned file that the very next real export is allowed to remove.
    fn abandon_due(&self) -> PathBuf {
        let path = self.abandon();
        age(&path, 2 * DAY);
        self.sight(&[&path]);
        age(&self.record_of(&path), 2 * DAY);
        path
    }
    /// The control for every "kept" assertion. A virus scanner may briefly hold a new file.
    fn is_removed(&self, path: &Path) -> bool {
        wait_for(|| {
            self.recover();
            !path.exists() && !self.record_of(path).exists()
        })
    }
    fn record_of(&self, path: &Path) -> PathBuf {
        let name = path.file_name().unwrap().to_str().unwrap();
        self.records.join(format!("{name}.json"))
    }
    fn entry(&self, path: &Path) -> Entry {
        serde_json::from_slice(&fs::read(self.record_of(path)).unwrap()).unwrap()
    }
    fn set_entry(&self, path: &Path, entry: &Entry) {
        fs::write(self.record_of(path), serde_json::to_vec(entry).unwrap()).unwrap();
    }
    fn signal(&self, name: &str) {
        fs::write(self.base.join(name), b"").unwrap();
    }
    fn signalled(&self, name: &str) -> bool {
        wait_for(|| self.base.join(name).exists())
    }
    fn spawn(&self, role: &str) -> Instance {
        Instance(
            Command::new(std::env::current_exe().unwrap())
                .args([WORKER, "--exact", "--ignored", "--nocapture"])
                .env(FIXTURE, &self.base)
                .env(ROLE, role)
                .stdout(Stdio::null())
                .spawn()
                .unwrap(),
        )
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// Another app instance. It never outlives the test, even when an assertion fails.
struct Instance(Child);
impl Instance {
    fn finish(&mut self) {
        assert!(wait_for(|| self.0.try_wait().unwrap().is_some()));
        assert_eq!(self.0.wait().unwrap().code(), Some(EXIT));
    }
    fn kill(&mut self) {
        self.0.kill().unwrap();
        self.0.wait().unwrap();
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for(mut done: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + LIMIT;
    while !done() {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}
fn count(folder: &Path) -> usize {
    fs::read_dir(folder).map_or(0, Iterator::count)
}
/// Zero fields stay unchanged. Attribute access also works while a file is held exclusively.
fn set_basic(path: &Path, info: FILE_BASIC_INFO) -> FILE_BASIC_INFO {
    let file = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .open(path)
        .unwrap();
    // SAFETY: the handle is live and the buffer has the exact documented type and size.
    let set = unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileBasicInfo,
            (&raw const info).cast(),
            std::mem::size_of::<FILE_BASIC_INFO>() as u32,
        )
    };
    assert_ne!(set, 0, "{}", std::io::Error::last_os_error());
    basic(&file).unwrap()
}
fn set_changed(path: &Path, changed: SystemTime) {
    let since = changed.duration_since(UNIX_EPOCH).unwrap();
    let ticks = (since.as_nanos() / 100) as i64 + 116_444_736_000_000_000;
    let info = FILE_BASIC_INFO {
        ChangeTime: ticks,
        ..Default::default()
    };
    assert_eq!(set_basic(path, info).ChangeTime, ticks);
}
fn age(path: &Path, age: Duration) {
    set_changed(path, SystemTime::now() - age);
}
fn set_attributes(path: &Path, attributes: u32) {
    let info = FILE_BASIC_INFO {
        FileAttributes: attributes,
        ..Default::default()
    };
    let set = set_basic(path, info).FileAttributes;
    assert_eq!((set ^ attributes) & UNUSUAL, 0);
}

#[test]
#[ignore = "child process only; the parent supplies a disposable fixture"]
fn instance_worker() {
    let base = PathBuf::from(std::env::var_os(FIXTURE).expect("disposable fixture"));
    assert_eq!(
        base.parent(),
        Some(fs::canonicalize(std::env::temp_dir()).unwrap().as_path())
    );
    assert!(base.join(MARKER).is_file());
    // Never dropped, because only the parent may remove the fixture.
    let f = std::mem::ManuallyDrop::new(Fixture::at(base));
    match std::env::var(ROLE).unwrap().as_str() {
        "export" => export_until_killed(&f),
        "writers" => write_other_data(&f),
        role => {
            f.signal(&format!("ready-{role}"));
            assert!(f.signalled("go"));
            f.recover();
        }
    }
    std::process::exit(EXIT);
}
/// Both staging files are closed, so only the open records show that the exports are active.
fn export_until_killed(f: &Fixture) {
    let [first, _second] = ["first.mp4", "second.mp4"].map(|name| {
        let mut output = f.output(name);
        output.file().write_all(name.as_bytes()).unwrap();
        output.verify_closed(|_| Ok(())).unwrap();
        output
    });
    f.signal("ready");
    assert!(f.signalled("go"));
    first.commit().unwrap();
    f.signal("committed");
    f.signalled("never");
}
/// Records are on here, as in the desktop app.
fn write_other_data(f: &Fixture) {
    ROOT.set(f.records.clone()).unwrap();
    let text = |path: &Path| path.to_str().unwrap().to_owned();
    let photo = f.folder.join("photo.jpg");
    let tagged =
        crate::bulk_create_tags(text(&f.folder), vec![text(&photo)], vec!["tag".into()]).unwrap();
    assert_eq!((tagged.created, tagged.errors.len()), (1, 0));
    let json = StagedOutput::new(&f.folder.join("project.json")).unwrap();
    // Neither a new record nor any cleanup.
    assert_eq!((count(&f.records), staged(f)), (1, 2));
    json.commit().unwrap();
    // The check before a video export's free-space test does clean up.
    crate::safe_output::recover_exports(&f.folder);
    assert_eq!((count(&f.records), staged(f)), (0, 0));
    let export = StagedOutput::new_export(&f.folder.join("copy.png")).unwrap();
    assert!(f.record_of(export.temporary_path()).exists());
    assert_eq!((count(&f.records), staged(f)), (1, 1));
    drop(export);
}
fn staged(f: &Fixture) -> usize {
    fs::read_dir(&f.folder)
        .unwrap()
        .filter(|entry| generated(entry.as_ref().unwrap().file_name().to_str().unwrap()))
        .count()
}

#[test]
fn an_export_active_in_another_process_survives_until_that_process_is_killed() {
    let f = Fixture::new();
    let mut other = f.spawn("export");
    assert!(f.signalled("ready"));
    f.recover();
    assert_eq!((staged(&f), count(&f.records)), (2, 2));
    f.signal("go");
    assert!(f.signalled("committed"));
    f.recover();
    assert_eq!((staged(&f), count(&f.records)), (1, 1));
    other.kill();
    assert!(wait_for(|| {
        f.recover();
        staged(&f) == 0 && count(&f.records) == 0
    }));
    assert_eq!(count(&f.folder), 1);
    assert_eq!(fs::read(f.folder.join("first.mp4")).unwrap(), b"first.mp4");
}

#[test]
fn two_processes_recovering_together_delete_only_proven_files() {
    let f = Fixture::new();
    let valid: Vec<_> = (0..12).map(|_| f.abandon()).collect();
    let unowned = f.staging_path();
    fs::write(&unowned, b"unowned").unwrap();
    let replaced = f.abandon();
    let moved = f.folder.join("moved.mp4");
    fs::rename(&replaced, &moved).unwrap();
    fs::write(&replaced, b"replacement").unwrap();
    let mut others = ["one", "two"].map(|role| f.spawn(role));
    assert!(f.signalled("ready-one") && f.signalled("ready-two"));
    f.signal("go");
    others.iter_mut().for_each(Instance::finish);
    assert!(valid.iter().all(|path| f.is_removed(path)));
    assert_eq!(fs::read(&unowned).unwrap(), b"unowned");
    assert_eq!(fs::read(&replaced).unwrap(), b"replacement");
    assert_eq!(fs::read(&moved).unwrap(), b"partial export");
}

#[test]
fn every_identity_field_must_match_and_none_can_point_at_another_file() {
    let f = Fixture::new();
    let changes: [fn(&mut Entry); 4] = [
        |entry| entry.file.volume ^= 1,
        |entry| entry.file.file[0] ^= 1,
        |entry| entry.folder.volume ^= 1,
        |entry| entry.folder.file[0] ^= 1,
    ];
    for (index, change) in changes.into_iter().enumerate() {
        let path = f.abandon();
        let mut entry = f.entry(&path);
        change(&mut entry);
        f.set_entry(&path, &entry);
        f.recover();
        assert!(path.exists(), "field {index}");
    }
    // A record that carries another file's complete identity deletes neither file.
    let (named, identified) = (f.abandon(), f.abandon());
    let name = f.entry(&named).name;
    let entry = Entry {
        name,
        ..f.entry(&identified)
    };
    f.set_entry(&named, &entry);
    fs::remove_file(f.record_of(&identified)).unwrap();
    f.recover();
    assert!(named.exists() && identified.exists());
    // Rewriting a record without a change keeps it valid, so the changes above decided.
    let control = f.abandon();
    f.set_entry(&control, &f.entry(&control));
    assert!(f.is_removed(&control));
}

#[test]
fn a_linked_record_or_an_unusual_attribute_prevents_cleanup_until_resolved() {
    let f = Fixture::new();
    let linked = f.abandon();
    let alias = f.base.join("alias.json");
    fs::hard_link(f.record_of(&linked), &alias).unwrap();
    let bytes = fs::read(&alias).unwrap();
    let (offline_file, offline_record) = (f.abandon(), f.abandon());
    let marked = [offline_file.clone(), f.record_of(&offline_record)];
    for path in &marked {
        set_attributes(path, FILE_ATTRIBUTE_OFFLINE);
    }
    f.recover();
    let paths = [linked, offline_file, offline_record];
    for path in &paths {
        assert!(path.exists() && f.record_of(path).exists());
    }
    assert_eq!(fs::read(&alias).unwrap(), bytes);
    fs::remove_file(&alias).unwrap();
    for path in &marked {
        set_attributes(path, FILE_ATTRIBUTE_NORMAL);
    }
    assert!(paths.iter().all(|path| f.is_removed(path)));
}

#[test]
fn lookalikes_beside_a_valid_abandoned_file_are_kept() {
    let f = Fixture::new();
    let path = f.abandon();
    let name = path.file_name().unwrap().to_str().unwrap();
    let nested = f.folder.join("nested");
    fs::create_dir(&nested).unwrap();
    let lookalikes = [
        nested.join(name),
        f.base.join(name),
        f.folder.join(format!("{name}.json")),
        f.folder.join(name.replace(".tmp", "0.tmp")),
        f.folder.join(name.replace("-1-", "-2-")),
    ];
    for lookalike in &lookalikes {
        fs::copy(&path, lookalike).unwrap();
        age(lookalike, 2 * DAY);
    }
    assert!(f.is_removed(&path));
    for lookalike in &lookalikes {
        assert_eq!(fs::read(lookalike).unwrap(), b"partial export");
    }
}

#[test]
fn a_commit_that_loses_to_a_racing_destination_leaves_nothing_that_can_delete_the_winner() {
    let f = Fixture::new();
    let winner = f.folder.join("export.png");
    let mut output = f.output("export.png");
    output.file().write_all(b"complete").unwrap();
    fs::write(&winner, b"other app").unwrap();
    assert!(output.commit().is_err());
    assert_eq!((count(&f.folder), count(&f.records)), (1, 0));
    // The same race while a scanner blocks removal. The leftover is no longer owned.
    fs::remove_file(&winner).unwrap();
    let output = f.output("export.png");
    let leftover = output.temporary_path().to_owned();
    let scanner = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(&leftover)
        .unwrap();
    fs::write(&winner, b"other app").unwrap();
    assert!(output.commit().is_err());
    drop(scanner);
    f.recover();
    assert!(leftover.exists());
    assert_eq!(count(&f.records), 0);
    assert_eq!(fs::read(&winner).unwrap(), b"other app");
}

#[test]
fn concurrent_exports_in_one_folder_all_finish_and_never_remove_each_other() {
    const EXPORTS: usize = 8;
    let f = Fixture::new();
    let abandoned = f.abandon_due(); // Every export below tries to clean this up.
    let (start, active, finish) = (
        Barrier::new(EXPORTS),
        Barrier::new(EXPORTS + 1),
        Barrier::new(EXPORTS + 1),
    );
    // Results are checked after the last barrier, so a failure cannot leave a thread waiting.
    let (unrecorded, results) = std::thread::scope(|scope| {
        let exports: Vec<_> = (0..EXPORTS)
            .map(|index| {
                let (f, start, active, finish) = (&f, &start, &active, &finish);
                scope.spawn(move || {
                    let destination = f.folder.join(format!("{index}.png"));
                    start.wait();
                    let output = StagedOutput::new_recorded(&destination, Some(&f.records));
                    let recorded = output
                        .as_ref()
                        .is_ok_and(|output| f.record_of(output.temporary_path()).exists());
                    active.wait();
                    finish.wait();
                    let mut output = output?;
                    output
                        .file()
                        .write_all(&[index as u8])
                        .map_err(|e| e.to_string())?;
                    if index % 2 == 0 {
                        output.commit()?;
                    }
                    Ok::<_, String>(recorded)
                })
            })
            .collect();
        active.wait();
        f.recover();
        let unrecorded = EXPORTS.abs_diff(staged(&f) - usize::from(abandoned.exists()));
        finish.wait();
        let results: Vec<_> = exports.into_iter().map(|e| e.join().unwrap()).collect();
        (unrecorded, results)
    });
    assert_eq!(unrecorded, 0);
    assert_eq!(results, vec![Ok(true); EXPORTS]);
    assert!(f.is_removed(&abandoned));
    assert_eq!((count(&f.folder), count(&f.records)), (EXPORTS / 2, 0));
    for index in (0..EXPORTS).step_by(2) {
        let saved = f.folder.join(format!("{index}.png"));
        assert_eq!(fs::read(saved).unwrap(), [index as u8]);
    }
}

#[test]
fn the_next_export_removes_only_files_unchanged_for_the_quiet_period() {
    let f = Fixture::new();
    let [old, recent, future] = [(); 3].map(|()| f.abandon());
    age(&old, QUIET + HOUR);
    age(&recent, QUIET - HOUR);
    set_changed(&future, SystemTime::now() + 2 * DAY); // The clock was set back.
    f.sight(&[&old, &recent, &future]);
    for path in [&old, &recent, &future] {
        age(&f.record_of(path), QUIET + HOUR);
    }
    assert!(wait_for(|| {
        drop(f.output("next.png"));
        !old.exists()
    }));
    assert!(recent.exists() && f.record_of(&recent).exists());
    assert!(future.exists() && f.record_of(&future).exists());
}

#[test]
fn a_first_sighting_never_deletes_and_the_quiet_period_starts_there() {
    let f = Fixture::new();
    let path = f.abandon();
    let record = f.record_of(&path);
    // Both are far older than the quiet period before any later export looks.
    age(&path, 3650 * DAY);
    age(&record, EXPIRES - DAY);
    recover(&f.records, &f.folder, Duration::ZERO);
    assert!(path.exists());
    f.sight(&[&path]);
    for _ in 0..3 {
        drop(f.output("next.png"));
    }
    assert!(path.exists() && f.entry(&path).found.is_some());
    // Only the time since the sighting counts.
    age(&record, QUIET - HOUR);
    drop(f.output("next.png"));
    assert!(path.exists() && record.exists());
    age(&record, QUIET + HOUR);
    assert!(wait_for(|| {
        drop(f.output("next.png"));
        !path.exists()
    }));
    assert!(!record.exists());
}

#[test]
fn an_expired_record_is_forgotten_without_touching_its_file_or_an_active_export() {
    let f = Fixture::new();
    let mut active = f.output("long.mp4");
    active.file().write_all(b"long").unwrap();
    let staging = active.temporary_path().to_owned();
    let [expired, damaged, current] = [(); 3].map(|()| f.abandon());
    fs::write(f.record_of(&damaged), b"{").unwrap();
    let notes = f.records.join("notes.json");
    fs::write(&notes, b"{}").unwrap();
    for path in [&staging, &expired, &damaged] {
        age(&f.record_of(path), EXPIRES + DAY);
    }
    age(&notes, EXPIRES + DAY);
    age(&f.record_of(&current), EXPIRES - DAY);
    let other = f.base.join("other exports");
    fs::create_dir(&other).unwrap();
    assert!(wait_for(|| {
        recover(&f.records, &other, Duration::ZERO);
        !f.record_of(&expired).exists() && !f.record_of(&damaged).exists()
    }));
    assert!(f.record_of(&staging).exists() && f.record_of(&current).exists() && notes.exists());
    // The forgotten files stay, also when their own folder is used again.
    f.recover();
    assert!(expired.exists() && damaged.exists() && staging.exists());
    let saved = active.commit().unwrap();
    assert_eq!(fs::read(saved).unwrap(), b"long");
}

#[test]
fn only_listed_exports_are_recorded_and_other_writers_never_clean_up() {
    let f = Fixture::new();
    fs::write(f.folder.join("photo.jpg"), b"synthetic photo").unwrap();
    let abandoned = f.abandon_due(); // Any recorded output in this folder would remove it.
    f.spawn("writers").finish();
    assert!(!abandoned.exists());
    // Vault, waveform cache and project writers cannot all run here. A new recorded caller
    // must be added to this list on purpose.
    let mut callers = vec![];
    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            if path.is_dir() {
                folders.push(path);
            } else if name.ends_with(".rs")
                && !name.ends_with("tests.rs")
                && name != "safe_output.rs"
            {
                let source = fs::read_to_string(&path).unwrap();
                if [
                    "::new_export(",
                    "::new_recorded(",
                    "Record::create(",
                    "::recover_exports(",
                ]
                .iter()
                .any(|call| source.contains(call))
                {
                    callers.push(name);
                }
            }
        }
    }
    callers.sort();
    assert_eq!(
        callers,
        [
            "crossfade_publish.rs",
            "edit_export.rs",
            "gedcom_export.rs", // Its test shows that the record holds no family details.
            "video_export.rs"
        ]
    );
}

#[path = "export_records_live_tests.rs"]
mod live_tests;
