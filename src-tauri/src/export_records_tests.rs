use super::*;
use crate::safe_output::StagedOutput;

const WORKER: &str = "export_records::tests::abandoning_worker";
const FIXTURE: &str = "OPEN_PHOTO_EXPORT_RECORD_FIXTURE";
const MARKER: &str = "synthetic-export-record-fixture";
const EXIT: i32 = 86;

/// A disposable folder with an export folder, and a records folder that does not exist yet.
struct Fixture {
    base: PathBuf,
    folder: PathBuf,
    records: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let base = std::env::temp_dir().join(format!(
            "openphoto-export-records-{}",
            crate::video_project::id()
        ));
        fs::create_dir(&base).unwrap();
        fs::write(base.join(MARKER), b"").unwrap();
        let base = fs::canonicalize(base).unwrap();
        fs::create_dir(base.join("exports")).unwrap();
        Self {
            folder: base.join("exports"),
            records: base.join("app-data").join("records"),
            base,
        }
    }
    fn output(&self, name: &str) -> StagedOutput {
        StagedOutput::new_recorded(&self.folder.join(name), Some(&self.records)).unwrap()
    }
    /// What a crash leaves: the staging file and a closed record, with no cleanup.
    fn abandon(&self) -> PathBuf {
        let path = self.folder.join(format!(
            ".openphoto-1-1798000000000000000-{}.tmp",
            crate::video_project::id()
                .bytes()
                .fold(0u64, |sum, byte| sum
                    .wrapping_mul(31)
                    .wrapping_add(byte.into()))
        ));
        let mut file = File::create_new(&path).unwrap();
        drop(Record::create(&self.records, &self.folder, &path, &file).unwrap());
        file.write_all(b"partial export").unwrap();
        path
    }
    /// Two later exports: one finds the file, the next may remove it.
    fn recover(&self) {
        recover(&self.records, &self.folder, Duration::ZERO);
        recover(&self.records, &self.folder, Duration::ZERO);
    }
    fn records(&self) -> usize {
        fs::read_dir(&self.records).map_or(0, Iterator::count)
    }
    fn record_of(&self, path: &Path) -> PathBuf {
        let name = path.file_name().unwrap().to_str().unwrap();
        self.records.join(format!("{name}.json"))
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
#[ignore = "child process only; the parent supplies a disposable fixture"]
fn abandoning_worker() {
    let base = PathBuf::from(std::env::var_os(FIXTURE).expect("disposable fixture"));
    assert_eq!(
        base.parent(),
        Some(fs::canonicalize(std::env::temp_dir()).unwrap().as_path())
    );
    assert!(base.join(MARKER).is_file());
    let mut output = StagedOutput::new_recorded(
        &base.join("exports").join("video.mp4"),
        Some(&base.join("app-data").join("records")),
    )
    .unwrap();
    output.file().write_all(b"partial export").unwrap();
    std::process::exit(EXIT); // No destructor runs, as after a crash.
}

#[test]
fn an_export_abandoned_by_an_ended_process_is_removed_by_a_later_export() {
    let f = Fixture::new();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([WORKER, "--exact", "--ignored", "--test-threads=1"])
        .env(FIXTURE, &f.base)
        .stdout(std::process::Stdio::null())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(EXIT));
    assert_eq!(fs::read_dir(&f.folder).unwrap().count(), 1);
    assert_eq!(f.records(), 1);
    // The next export runs its own check, which leaves a recent file alone.
    drop(f.output("next.mp4"));
    assert_eq!(fs::read_dir(&f.folder).unwrap().count(), 1);
    f.recover();
    assert_eq!(fs::read_dir(&f.folder).unwrap().count(), 0);
    assert_eq!(f.records(), 0);
}

#[test]
fn a_native_encoder_that_truncates_the_staging_file_keeps_its_identity() {
    let f = Fixture::new();
    let path = f.abandon();
    // FFmpeg's -y uses the same create-always disposition.
    fs::write(&path, b"encoded elsewhere").unwrap();
    f.recover();
    assert!(!path.exists());
}

#[test]
fn a_recent_change_protects_the_file_whatever_modified_time_it_carries() {
    let f = Fixture::new();
    let path = f.abandon();
    File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(UNIX_EPOCH + Duration::from_secs(1_000_000_000))
        .unwrap();
    for _ in 0..3 {
        recover(&f.records, &f.folder, QUIET);
    }
    assert!(path.exists());
    assert_eq!(f.records(), 1);
}

#[test]
fn a_file_changed_in_place_after_it_was_found_is_kept_for_good() {
    let f = Fixture::new();
    let path = f.abandon();
    recover(&f.records, &f.folder, Duration::ZERO);
    assert!(path.exists());
    // Same file ID and creation time, so only the change time shows the new content.
    std::thread::sleep(Duration::from_millis(20));
    fs::write(&path, b"someone's work").unwrap();
    f.recover();
    assert_eq!(fs::read(&path).unwrap(), b"someone's work");
    assert_eq!(f.records(), 0);
}

#[test]
fn an_active_export_is_never_touched_even_while_its_file_is_closed() {
    let f = Fixture::new();
    let mut output = f.output("export.png");
    output.file().write_all(b"complete").unwrap();
    let path = output.temporary_path().to_owned();
    f.recover();
    assert!(path.exists());
    // Native encoders and verification leave gaps with no open handle.
    output
        .verify_closed(|path| {
            f.recover();
            assert!(path.exists());
            Ok(())
        })
        .unwrap();
    f.recover();
    assert_eq!(f.records(), 1);
    let saved = output.commit().unwrap();
    assert_eq!(f.records(), 0);
    f.recover();
    assert_eq!(fs::read(saved).unwrap(), b"complete");
}

#[test]
fn a_file_in_use_by_any_program_is_kept_until_it_is_closed() {
    let f = Fixture::new();
    let path = f.abandon();
    let reader = File::open(&path).unwrap();
    f.recover();
    assert!(path.exists());
    assert_eq!(f.records(), 1);
    drop(reader);
    f.recover();
    assert!(!path.exists());
}

#[test]
fn another_instance_holding_the_record_blocks_cleanup() {
    let f = Fixture::new();
    let path = f.abandon();
    let held = open_record(&f.record_of(&path)).unwrap();
    f.recover();
    assert!(path.exists());
    drop(held);
    f.recover();
    assert!(!path.exists());
}

#[test]
fn a_replacement_with_the_same_name_bytes_and_times_is_kept() {
    let f = Fixture::new();
    let path = f.abandon();
    let times = path.metadata().unwrap();
    let moved = f.folder.join("moved.tmp");
    fs::rename(&path, &moved).unwrap();
    fs::copy(&moved, &path).unwrap();
    {
        use std::os::windows::fs::FileTimesExt;
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_times(
                fs::FileTimes::new()
                    .set_created(times.created().unwrap())
                    .set_modified(times.modified().unwrap()),
            )
            .unwrap();
    }
    f.recover();
    assert_eq!(fs::read(&path).unwrap(), b"partial export");
    assert_eq!(fs::read(&moved).unwrap(), b"partial export");
    // The mismatch settles the record, so it can never match later.
    assert_eq!(f.records(), 0);
}

#[test]
fn a_reused_file_id_with_another_creation_time_is_kept() {
    let f = Fixture::new();
    let path = f.abandon();
    let record = f.record_of(&path);
    let mut entry: Entry = serde_json::from_slice(&fs::read(&record).unwrap()).unwrap();
    entry.created -= 1;
    fs::write(&record, serde_json::to_vec(&entry).unwrap()).unwrap();
    f.recover();
    assert!(path.exists());
}

#[test]
fn renamed_linked_and_read_only_files_are_kept() {
    let f = Fixture::new();
    let renamed = f.abandon();
    let kept = f.folder.join("I want this.mp4");
    fs::rename(&renamed, &kept).unwrap();
    let linked = f.abandon();
    let alias = f.base.join("alias.mp4");
    fs::hard_link(&linked, &alias).unwrap();
    let protected = f.abandon();
    let set_read_only = |value| {
        let mut permissions = protected.metadata().unwrap().permissions();
        permissions.set_readonly(value);
        fs::set_permissions(&protected, permissions).unwrap();
    };
    set_read_only(true);
    f.recover();
    assert!(kept.exists() && linked.exists() && alias.exists() && protected.exists());
    set_read_only(false);
}

#[test]
fn a_directory_or_junction_at_the_recorded_name_is_kept() {
    let f = Fixture::new();
    let target = f.base.join("target");
    fs::create_dir(&target).unwrap();
    fs::write(target.join("photo.jpg"), b"original").unwrap();
    let directory = f.abandon();
    fs::remove_file(&directory).unwrap();
    fs::create_dir(&directory).unwrap();
    let junction = f.abandon();
    fs::remove_file(&junction).unwrap();
    link(&junction, &target);
    f.recover();
    assert!(directory.is_dir());
    assert!(fs::symlink_metadata(&junction).is_ok());
    assert_eq!(fs::read(target.join("photo.jpg")).unwrap(), b"original");
    fs::remove_dir(junction).unwrap();
}
fn link(at: &Path, target: &Path) {
    // mklink does not accept verbatim paths.
    let plain = |path: &Path| {
        path.to_str()
            .unwrap()
            .trim_start_matches(r"\\?\")
            .to_owned()
    };
    let output = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([plain(at), plain(target)])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn a_replaced_export_folder_and_other_folders_are_left_alone() {
    let f = Fixture::new();
    let path = f.abandon();
    let name = path.file_name().unwrap().to_owned();
    let old = f.base.join("old exports");
    fs::rename(&f.folder, &old).unwrap();
    fs::create_dir(&f.folder).unwrap();
    fs::write(&path, b"someone else").unwrap();
    f.recover();
    assert_eq!(fs::read(&path).unwrap(), b"someone else");
    assert!(old.join(&name).exists());
    assert_eq!(f.records(), 1);
    // The moved folder is still the recorded one.
    recover(&f.records, &old, Duration::ZERO);
    recover(&f.records, &old, Duration::ZERO);
    assert!(!old.join(&name).exists());
    assert_eq!(fs::read(&path).unwrap(), b"someone else");
}

#[test]
fn missing_damaged_foreign_or_misnamed_records_delete_nothing() {
    let f = Fixture::new();
    let paths: Vec<_> = (0..6).map(|_| f.abandon()).collect();
    let records: Vec<_> = paths.iter().map(|path| f.record_of(path)).collect();
    let good = fs::read_to_string(&records[0]).unwrap();
    fs::remove_file(&records[0]).unwrap();
    fs::write(&records[1], &good[..good.len() / 2]).unwrap();
    fs::write(&records[2], &good).unwrap(); // Names a different file.
    let newer = fs::read_to_string(&records[3]).unwrap();
    fs::write(
        &records[3],
        newer.replacen("\"version\":1", "\"version\":2", 1),
    )
    .unwrap();
    fs::write(&records[4], vec![b' '; MAX_RECORD_BYTES as usize + 1]).unwrap();
    fs::rename(&records[5], f.records.join("notes.json")).unwrap();
    f.recover();
    assert!(paths.iter().all(|path| path.exists()));
    assert!(f.records.join("notes.json").exists());
}

#[test]
fn only_exact_generated_names_are_considered() {
    assert!(generated(".openphoto-12345-1798000000000000000-1.tmp"));
    for name in [
        ".openphoto-xmp-12345-1798000000000000000-1.tmp",
        ".openphoto-12345-1798000000000000000-1.jpg",
        ".openphoto-12345-179800000000000000-1.tmp",
        ".openphoto-12345-1798000000000000000-1-2.tmp",
        ".openphoto-12345-1798000000000000000-.tmp",
        ".openphoto-1/2-1798000000000000000-1.tmp",
        ".openphoto-..\\2-1798000000000000000-1.tmp",
        ".openphoto-12345-1798000000000000000-1:s.tmp",
        "photo.jpg",
    ] {
        assert!(!generated(name), "{name}");
    }
}

#[test]
fn records_reveal_no_path_or_filename_chosen_by_the_user() {
    let f = Fixture::new();
    let output = f.output("private holiday.png");
    let record = f.record_of(output.temporary_path());
    assert_eq!(f.records(), 1);
    drop(output);
    assert_eq!(f.records(), 0);
    assert!(!record.exists());
    let path = f.abandon();
    let text = fs::read_to_string(f.record_of(&path)).unwrap();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut keys: Vec<_> = value.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(
        keys,
        ["created", "file", "folder", "found", "name", "version"]
    );
    for private in ["exports", "holiday", "openphoto-export-records"] {
        assert!(!text.contains(private));
    }
}

#[test]
fn an_unusable_records_folder_never_stops_an_export() {
    let f = Fixture::new();
    fs::create_dir(f.base.join("app-data")).unwrap();
    let outside = f.base.join("outside");
    fs::create_dir(&outside).unwrap();
    link(&f.records, &outside);
    let mut output = f.output("linked.png");
    output.file().write_all(b"complete").unwrap();
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
    output.commit().unwrap();
    fs::remove_dir(&f.records).unwrap();
    fs::write(&f.records, b"a file").unwrap();
    f.output("blocked.png").commit().unwrap();
    fs::remove_file(&f.records).unwrap();
    fs::create_dir(&f.records).unwrap();
    for index in 0..MAX_RECORDS {
        fs::write(f.records.join(index.to_string()), b"").unwrap();
    }
    f.output("full.png").commit().unwrap();
    assert_eq!(f.records(), MAX_RECORDS);
    assert_eq!(fs::read_dir(&f.folder).unwrap().count(), 3);
}

#[test]
fn a_failed_removal_keeps_the_record_for_a_later_export() {
    let f = Fixture::new();
    let output = f.output("export.png");
    let path = output.temporary_path().to_owned();
    let scanner = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(&path)
        .unwrap();
    drop(output);
    assert!(path.exists());
    assert_eq!(f.records(), 1);
    drop(scanner);
    f.recover();
    assert!(!path.exists());
    assert_eq!(f.records(), 0);
}

#[test]
fn records_are_off_unless_the_desktop_app_enables_them() {
    assert!(root().is_none());
    let f = Fixture::new();
    let output = StagedOutput::new_export(&f.folder.join("export.png")).unwrap();
    assert!(!f.records.exists());
    drop(output);
}
