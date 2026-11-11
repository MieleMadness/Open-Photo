//! Disposable fixtures only. No original media, user cache or XMP is opened.
use super::observe;
use crate::waveform_cache::{digest, Cache, Record};
use std::{fs, path::PathBuf};

struct Fixture {
    base: PathBuf,
    root: PathBuf,
    key: String,
}
impl Fixture {
    fn new() -> Self {
        let base = std::env::temp_dir().join(format!(
            "openphoto-waveform-observer-{}",
            crate::video_project::id()
        ));
        fs::create_dir(&base).unwrap();
        Self {
            root: base.join("audio-waveforms-v1"),
            base,
            key: "a".repeat(64),
        }
    }
    fn populated() -> Self {
        let f = Self::new();
        let cache = Cache::open(f.root.clone()).unwrap();
        cache.write(&f.key, &[50; 64], &|| false).unwrap();
        drop(cache);
        f
    }
    fn path(&self) -> PathBuf {
        self.root.join(format!("{}.json", self.key))
    }
    fn record(&self, key: &str) {
        let peaks = vec![50; 64];
        fs::write(
            self.root.join(format!("{key}.json")),
            serde_json::to_vec(&Record {
                version: 1,
                key: key.into(),
                digest: digest(key, &peaks),
                peaks,
            })
            .unwrap(),
        )
        .unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}
#[test]
fn absent_cache_is_not_created_and_later_creation_invalidates_it() {
    let f = Fixture::new();
    let held = observe(&f.root, &|| Ok(())).unwrap();
    held.recheck(&|| Ok(())).unwrap();
    assert!(!f.root.exists());
    assert!(held.limitation().contains("absent"));
    drop(Cache::open(f.root.clone()).unwrap());
    assert!(held.recheck(&|| Ok(())).is_err());
}
#[test]
fn missing_parents_and_excessive_depth_are_not_created_or_silently_skipped() {
    let f = Fixture::new();
    let missing = f.base.join("missing-parent");
    assert!(observe(&missing.join("audio-waveforms-v1"), &|| Ok(())).is_err());
    assert!(!missing.exists());
    let mut deep = f.base.clone();
    for _ in 0..65 {
        deep.push("child");
    }
    assert!(observe(&deep, &|| Ok(()))
        .err()
        .unwrap()
        .contains("64-directory"));
    assert!(!f.base.join("child").exists());
}
#[test]
fn maximum_sized_valid_record_is_observed_without_rewriting_its_format() {
    let f = Fixture::populated();
    let mut bytes = fs::read(f.path()).unwrap();
    bytes.resize(4096, b' ');
    fs::write(f.path(), &bytes).unwrap();
    let held = observe(&f.root, &|| Ok(())).unwrap();
    held.recheck(&|| Ok(())).unwrap();
    assert_eq!(fs::read(f.path()).unwrap(), bytes);
}
#[test]
fn existing_records_are_read_only_private_and_release_all_handles() {
    let f = Fixture::populated();
    let bytes = fs::read(f.path()).unwrap();
    let lease = fs::read(f.root.join("lease")).unwrap();
    let held = observe(&f.root, &|| Ok(())).unwrap();
    held.recheck(&|| Ok(())).unwrap();
    assert!(held.limitation().contains("opaque keys"));
    assert!(!held.limitation().contains(&f.key));
    assert_eq!(fs::read(f.path()).unwrap(), bytes);
    assert_eq!(fs::read(f.root.join("lease")).unwrap(), lease);
    assert_eq!(fs::read_dir(&f.root).unwrap().count(), 2);
    assert!(Cache::open(f.root.clone()).is_err());
    assert!(fs::write(f.path(), b"replace").is_err());
    assert!(fs::rename(&f.root, f.base.join("renamed")).is_err());
    drop(held);
    drop(Cache::open(f.root.clone()).unwrap());
    fs::rename(&f.root, f.base.join("renamed")).unwrap();
}
#[test]
fn active_writer_is_rejected_without_changing_its_cache() {
    let f = Fixture::populated();
    let bytes = fs::read(f.path()).unwrap();
    let writer = Cache::open(f.root.clone()).unwrap();
    assert!(observe(&f.root, &|| Ok(())).is_err());
    assert_eq!(writer.read(&f.key).unwrap(), vec![50; 64]);
    drop(writer);
    assert_eq!(fs::read(f.path()).unwrap(), bytes);
    observe(&f.root, &|| Ok(())).unwrap();
}
#[test]
fn missing_or_nonempty_lease_is_not_created_or_repaired() {
    let f = Fixture::populated();
    fs::remove_file(f.root.join("lease")).unwrap();
    assert!(observe(&f.root, &|| Ok(())).is_err());
    assert!(!f.root.join("lease").exists());
    fs::write(f.root.join("lease"), b"sentinel").unwrap();
    assert!(observe(&f.root, &|| Ok(())).is_err());
    assert_eq!(fs::read(f.root.join("lease")).unwrap(), b"sentinel");
}
#[test]
fn corrupt_records_are_never_repaired_or_removed() {
    for malformed in [b"not json".to_vec(), b"{}".to_vec(), vec![b' '; 4097]] {
        let f = Fixture::populated();
        fs::write(f.path(), &malformed).unwrap();
        assert!(observe(&f.root, &|| Ok(())).is_err());
        assert_eq!(fs::read(f.path()).unwrap(), malformed);
        assert_eq!(fs::read_dir(&f.root).unwrap().count(), 2);
    }
}
#[test]
fn unsupported_record_versions_keys_peaks_and_digests_remain_untouched() {
    let f = Fixture::populated();
    let original: serde_json::Value = serde_json::from_slice(&fs::read(f.path()).unwrap()).unwrap();
    for (field, value) in [
        ("version", serde_json::json!(2)),
        ("key", serde_json::json!("b".repeat(64))),
        ("peaks", serde_json::json!([101])),
        ("digest", serde_json::json!("bad")),
        ("unexpected", serde_json::json!("private")),
    ] {
        let mut changed = original.clone();
        changed[field] = value;
        let bytes = serde_json::to_vec(&changed).unwrap();
        fs::write(f.path(), &bytes).unwrap();
        assert!(observe(&f.root, &|| Ok(())).is_err(), "{field}");
        assert_eq!(fs::read(f.path()).unwrap(), bytes);
    }
}
#[test]
fn record_budget_is_bounded_and_overflow_is_not_pruned() {
    let f = Fixture::populated();
    for n in 0..127 {
        f.record(&format!("{n:064x}"));
    }
    let held = observe(&f.root, &|| Ok(())).unwrap();
    held.recheck(&|| Ok(())).unwrap();
    drop(held);
    f.record(&"b".repeat(64));
    let error = observe(&f.root, &|| Ok(())).err().unwrap();
    assert!(error.contains("128-record"));
    assert_eq!(fs::read_dir(&f.root).unwrap().count(), 130);
}
#[test]
fn unknown_files_and_directories_remain_untouched() {
    let f = Fixture::populated();
    let temporary = f.root.join(".openphoto-retained.tmp");
    fs::write(&temporary, b"staging sentinel").unwrap();
    assert!(observe(&f.root, &|| Ok(())).is_err());
    assert_eq!(fs::read(&temporary).unwrap(), b"staging sentinel");
    fs::remove_file(temporary).unwrap();
    fs::create_dir(f.root.join(format!("{}.json", "b".repeat(64)))).unwrap();
    assert!(observe(&f.root, &|| Ok(())).is_err());
}
#[test]
fn later_namespace_addition_and_hardlink_count_changes_invalidate_observation() {
    let f = Fixture::populated();
    let held = observe(&f.root, &|| Ok(())).unwrap();
    f.record(&"b".repeat(64));
    assert!(held.recheck(&|| Ok(())).is_err());
    drop(held);
    let held = observe(&f.root, &|| Ok(())).unwrap();
    fs::hard_link(f.path(), f.base.join("external-alias")).unwrap();
    assert!(held.recheck(&|| Ok(())).is_err());
}
#[test]
fn linked_records_and_leases_are_rejected_without_touching_aliases() {
    for lease in [false, true] {
        let f = Fixture::populated();
        let path = if lease {
            f.root.join("lease")
        } else {
            f.path()
        };
        let bytes = fs::read(&path).unwrap();
        let alias = f.base.join("alias");
        fs::hard_link(&path, &alias).unwrap();
        assert!(observe(&f.root, &|| Ok(())).is_err());
        assert_eq!(fs::read(path).unwrap(), bytes);
        assert_eq!(fs::read(alias).unwrap(), bytes);
    }
}
#[test]
fn junction_cache_or_ancestor_is_rejected_and_target_is_preserved() {
    let f = Fixture::populated();
    let linked = f.base.join("linked");
    let output = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&linked)
        .arg(&f.root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(observe(&linked, &|| Ok(())).is_err());
    assert!(observe(&linked.join("absent"), &|| Ok(())).is_err());
    assert!(f.path().is_file());
    fs::remove_dir(linked).unwrap();
}
#[test]
fn cancellation_and_invalid_paths_release_observation_without_side_effects() {
    use std::cell::Cell;
    let f = Fixture::populated();
    let bytes = fs::read(f.path()).unwrap();
    let calls = Cell::new(0);
    assert!(observe(&f.root, &|| {
        calls.set(calls.get() + 1);
        if calls.get() > 5 {
            Err("cancelled".into())
        } else {
            Ok(())
        }
    })
    .is_err());
    assert!(observe(std::path::Path::new("relative"), &|| Ok(())).is_err());
    assert!(observe(&f.root.join("..").join("audio-waveforms-v1"), &|| Ok(())).is_err());
    let held = observe(&f.root, &|| Ok(())).unwrap();
    assert!(held.recheck(&|| Err("cancelled".into())).is_err());
    drop(held);
    drop(Cache::open(f.root.clone()).unwrap());
    assert_eq!(fs::read(f.path()).unwrap(), bytes);
}
