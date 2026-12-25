//! Another program tries to replace the staging file of a live export. That is refused while the
//! creating handle is open, so these tests close it first to reach the moment after that.
use super::*;

const OTHER: &[u8] = b"someone's work";

/// Move the app's file aside and put another file at its name.
fn replace(staging: &Path) -> PathBuf {
    let aside = staging.with_file_name("aside.mp4");
    fs::rename(staging, &aside).unwrap();
    fs::write(staging, OTHER).unwrap();
    aside
}
fn started(f: &Fixture, name: &str) -> (StagedOutput, PathBuf) {
    let mut output = f.output(name);
    output.file().write_all(b"partial export").unwrap();
    let staging = output.temporary_path().to_owned();
    (output, staging)
}
/// As `started`, with the protecting handle closed.
fn closed(f: &Fixture, name: &str) -> (StagedOutput, PathBuf) {
    let (mut output, staging) = started(f, name);
    output.verify_closed(|_| Ok(())).unwrap();
    (output, staging)
}
/// An export on a drive without dependable file identity.
fn unproven(f: &Fixture) -> (StagedOutput, PathBuf) {
    let destination = f.folder.join("export.mp4");
    let hold = |_: &File| Owned::Unproven(None);
    let mut output = StagedOutput::new_held(&destination, Some(&f.records), hold).unwrap();
    output.file().write_all(b"partial export").unwrap();
    let staging = output.temporary_path().to_owned();
    (output, staging)
}
/// Both files survive, nothing was published and no record can delete either one later.
fn assert_both_kept(f: &Fixture, staging: &Path, aside: &Path) {
    f.recover();
    assert_eq!(fs::read(staging).unwrap(), OTHER);
    assert_eq!(fs::read(aside).unwrap(), b"partial export");
    assert_eq!((count(&f.folder), count(&f.records)), (2, 0));
}

#[test]
fn nothing_can_take_the_staging_path_while_the_export_writes() {
    let f = Fixture::new();
    for unproven_drive in [false, true] {
        let (output, staging) = if unproven_drive {
            unproven(&f)
        } else {
            started(&f, "export.mp4")
        };
        let other = f.base.join("other.mp4");
        fs::write(&other, OTHER).unwrap();
        assert!(fs::rename(&staging, f.folder.join("aside.mp4")).is_err());
        assert!(fs::rename(&other, &staging).is_err());
        assert!(fs::remove_file(&staging).is_err());
        assert!(fs::rename(&f.folder, f.base.join("aside")).is_err());
        // A second name for the file does not help either: the first one still cannot go.
        let alias = f.base.join("alias.mp4");
        fs::hard_link(&staging, &alias).unwrap();
        assert!(fs::remove_file(&staging).is_err());
        assert!(fs::rename(&other, &staging).is_err());
        fs::remove_file(&other).unwrap();
        let saved = output.commit().unwrap();
        assert_eq!(fs::read(&saved).unwrap(), b"partial export");
        assert_eq!((count(&f.folder), count(&f.records)), (1, 0));
        fs::remove_file(saved).unwrap();
        fs::remove_file(alias).unwrap();
    }
}

#[test]
fn a_drive_without_file_identity_publishes_normally_and_never_deletes_by_name() {
    let f = Fixture::new();
    let (output, staging) = unproven(&f);
    assert_eq!(count(&f.records), 0); // No crash cleanup without proof.
    let saved = output.commit().unwrap();
    assert!(!staging.exists());
    assert_eq!(fs::read(&saved).unwrap(), b"partial export");
    // An existing destination is never replaced, and the unfinished file is left alone.
    fs::remove_file(&saved).unwrap();
    let (output, staging) = unproven(&f);
    fs::write(&saved, OTHER).unwrap();
    assert!(output.commit().is_err());
    assert_eq!(fs::read(&saved).unwrap(), OTHER);
    assert_eq!(fs::read(&staging).unwrap(), b"partial export");
    fs::remove_file(staging).unwrap();
    fs::remove_file(saved).unwrap();
    // Cancelling frees the space through the creating handle and leaves the empty file.
    let (output, staging) = unproven(&f);
    drop(output);
    assert_eq!(fs::read(staging).unwrap(), b"");
    assert_eq!(count(&f.folder), 1);
}

#[test]
fn a_replacement_on_a_drive_without_file_identity_is_kept_and_not_published() {
    for commit in [false, true] {
        let f = Fixture::new();
        let (mut output, staging) = unproven(&f);
        output.verify_closed(|_| Ok(())).unwrap();
        let aside = replace(&staging);
        // The same size, so only the file index differs.
        fs::write(&staging, b"another export").unwrap();
        if commit {
            assert_eq!(output.commit().unwrap_err(), REPLACED);
        } else {
            drop(output);
        }
        assert_eq!(fs::read(&staging).unwrap(), b"another export");
        assert_eq!(fs::read(&aside).unwrap(), b"partial export");
        assert_eq!(count(&f.folder), 2);
    }
    // Without anything to compare, nothing is published by name alone.
    let f = Fixture::new();
    let (_output, staging) = unproven(&f);
    let destination = f.folder.join("export.mp4");
    let unknown = Owned::Unproven(None);
    assert!(unknown.publish(&staging, &destination).is_err());
    assert!(staging.exists() && !destination.exists());
}

#[test]
fn an_export_folder_cannot_be_replaced_or_the_replacement_is_left_alone() {
    // On local NTFS the identity handle keeps the folder in place until the export ends.
    let f = Fixture::new();
    let aside = f.base.join("aside");
    let (output, _) = closed(&f, "export.mp4");
    assert!(fs::rename(&f.folder, &aside).is_err());
    output.commit().unwrap();
    fs::rename(&f.folder, &aside).unwrap();
    // Without that handle, the folder can move once the creating handle is closed.
    for commit in [false, true] {
        let f = Fixture::new();
        let (mut output, staging) = unproven(&f);
        output.verify_closed(|_| Ok(())).unwrap();
        let aside = f.base.join("aside");
        fs::rename(&f.folder, &aside).unwrap();
        fs::create_dir(&f.folder).unwrap();
        fs::write(&staging, OTHER).unwrap();
        if commit {
            assert!(output.commit().is_err());
        } else {
            drop(output);
        }
        assert_eq!(fs::read(&staging).unwrap(), OTHER);
        assert_eq!((count(&f.folder), count(&aside)), (1, 1));
    }
}

#[test]
fn cancelling_keeps_a_file_that_replaced_the_staging_file() {
    let f = Fixture::new();
    let (output, staging) = closed(&f, "export.mp4");
    let aside = replace(&staging);
    drop(output);
    assert_both_kept(&f, &staging, &aside);
}

#[test]
fn failed_verification_keeps_a_replacement_made_while_the_file_was_closed() {
    let f = Fixture::new();
    let (mut output, staging) = started(&f, "export.mp4");
    let mut aside = PathBuf::new();
    let failed = output.verify_closed(|path| {
        aside = replace(path);
        Err("synthetic failure".into())
    });
    assert!(failed.is_err());
    drop(output);
    assert_both_kept(&f, &staging, &aside);
}

#[test]
fn a_replacement_with_the_same_bytes_and_times_is_still_kept() {
    use std::os::windows::fs::FileTimesExt;
    let f = Fixture::new();
    let (output, staging) = closed(&f, "export.mp4");
    let aside = staging.with_file_name("aside.mp4");
    fs::rename(&staging, &aside).unwrap();
    fs::copy(&aside, &staging).unwrap();
    let times = aside.metadata().unwrap();
    let copied = fs::FileTimes::new()
        .set_created(times.created().unwrap())
        .set_modified(times.modified().unwrap());
    let replacement = File::options().write(true).open(&staging).unwrap();
    replacement.set_times(copied).unwrap();
    drop(replacement);
    drop(output);
    assert!(staging.exists() && aside.exists());
}

#[test]
fn a_replacement_is_never_published_as_the_export() {
    let f = Fixture::new();
    let (output, staging) = closed(&f, "export.mp4");
    let aside = replace(&staging);
    assert!(output.commit().is_err());
    assert!(!f.folder.join("export.mp4").exists());
    assert_both_kept(&f, &staging, &aside);
}

#[test]
fn a_directory_at_the_staging_name_is_neither_published_nor_removed() {
    let f = Fixture::new();
    let (output, staging) = closed(&f, "export.mp4");
    fs::rename(&staging, f.folder.join("aside.mp4")).unwrap();
    fs::create_dir(&staging).unwrap();
    fs::write(staging.join("photo.jpg"), OTHER).unwrap();
    assert!(output.commit().is_err());
    assert!(!f.folder.join("export.mp4").exists());
    assert_eq!(fs::read(staging.join("photo.jpg")).unwrap(), OTHER);
}

/// The production crossfade path, which runs without a record in tests. Its last source check
/// comes after staging, so it can stand in for another program at that moment.
#[test]
fn a_real_export_without_a_record_cannot_be_replaced_before_it_is_published() {
    for fail in [false, true] {
        let f = Fixture::new();
        let scratch = f.base.join("verified.mp4");
        fs::write(&scratch, b"partial export").unwrap();
        let destination = f.folder.join("export.mp4");
        let tried = std::cell::Cell::new(false);
        let result = crate::crossfade_publish::publish_verified(&scratch, &destination, 14, || {
            let staging = fs::read_dir(&f.folder)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .find(|path| generated(path.file_name().unwrap().to_str().unwrap()));
            if let Some(staging) = staging {
                assert!(fs::rename(&staging, f.folder.join("aside.mp4")).is_err());
                tried.set(true);
                if fail {
                    return Err("synthetic failure".into());
                }
            }
            Ok(())
        });
        assert!(tried.get());
        assert_eq!(result.is_err(), fail);
        assert_eq!(destination.exists(), !fail);
        assert_eq!(count(&f.folder), usize::from(!fail));
    }
}

#[test]
fn ordinary_cancel_and_commit_still_leave_only_the_finished_export() {
    let f = Fixture::new();
    // A reader that permits deletion must not keep the cancelled name visible.
    let (output, staging) = started(&f, "cancelled.mp4");
    let reader = File::open(&staging).unwrap();
    drop(output);
    assert!(!staging.exists());
    assert_eq!((count(&f.folder), count(&f.records)), (0, 0));
    drop(reader);
    for closed in [false, true] {
        let (mut output, _) = started(&f, "export.mp4");
        if closed {
            output.verify_closed(|_| Ok(())).unwrap();
        }
        let saved = output.commit().unwrap();
        // Nothing still holds the finished export.
        drop(
            OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&saved)
                .unwrap(),
        );
        assert_eq!(fs::read(&saved).unwrap(), b"partial export");
        assert_eq!((count(&f.folder), count(&f.records)), (1, 0));
        fs::remove_file(saved).unwrap();
    }
}
