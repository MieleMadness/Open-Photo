use miele_photo_ai_native::{pinned_manifest, verify_bundle, Checkpoint, Session, SessionOptions};
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};

#[test]
fn supported_options_and_pinned_manifest_are_closed() {
    for threads in [1, 2, 4] {
        assert!(SessionOptions::new(true, threads).is_ok());
    }
    for threads in [0, 3, 5, usize::MAX] {
        assert!(SessionOptions::new(true, threads).is_err());
    }
    let manifest = pinned_manifest();
    assert_eq!(manifest.files.len(), 10);
    assert_eq!(
        manifest.files.iter().map(|f| f.bytes).sum::<u64>(),
        541_792_313
    );
    let mut names = std::collections::HashSet::new();
    for file in &manifest.files {
        assert!(miele_photo_ai_core::valid_asset_name(&file.path));
        assert!(names.insert(file.path.to_ascii_lowercase()));
        assert!(!file.path.contains("audio"));
        assert!(file.bytes > 0);
        assert_eq!(file.sha256.len(), 64);
        assert!(file.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
    }
}

#[test]
fn invalid_bundle_never_initializes_the_host_runtime_or_changes_inputs() {
    let root = std::env::temp_dir().join(format!(
        "miele-native-admission-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let file = root.join("unlisted.bin");
    fs::write(&file, b"preserved").unwrap();
    let calls = AtomicUsize::new(0);
    let result = Session::load(&root, SessionOptions::new(true, 1).unwrap(), || {
        calls.fetch_add(1, Ordering::SeqCst);
        Err("unexpected runtime initialization".into())
    });
    assert!(result.err().unwrap().contains("Unlisted"));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(fs::read(&file).unwrap(), b"preserved");
    fs::remove_file(file).unwrap();
    let config = root.join("config.json");
    fs::write(&config, b"invalid").unwrap();
    assert!(verify_bundle(&root).unwrap_err().contains("size mismatch"));
    assert_eq!(fs::read(&config).unwrap(), b"invalid");
    fs::remove_file(config).unwrap();
    fs::remove_dir(root).unwrap();
}

#[test]
fn host_can_cancel_before_any_model_or_runtime_access() {
    let calls = AtomicUsize::new(0);
    let result = Session::load_checked(
        Path::new("unavailable-model-directory"),
        SessionOptions::new(false, 1).unwrap(),
        || {
            calls.fetch_add(1, Ordering::SeqCst);
            Err("runtime must remain untouched".into())
        },
        |point| {
            assert_eq!(point, Checkpoint::VerifyBundle);
            Err("synthetic cancellation".into())
        },
    );
    assert_eq!(result.err().unwrap(), "synthetic cancellation");
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}
