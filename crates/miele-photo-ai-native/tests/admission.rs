use miele_photo_ai_native::{pinned_manifest, verify_bundle, Checkpoint, Session, SessionOptions};
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};

/// The runtime permits one environment per process.
fn environment() -> Result<ort::environment::Environment, String> {
    static ENVIRONMENT: std::sync::OnceLock<Result<ort::environment::Environment, String>> =
        std::sync::OnceLock::new();
    ENVIRONMENT
        .get_or_init(|| {
            ort::init()
                .with_name("Admission tests")
                .with_telemetry(false)
                .build()
                .map_err(|e| e.to_string())
        })
        .clone()
}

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

#[cfg(feature = "diagnostics")]
#[test]
#[ignore = "verified local CPU bundle, no inference or trace files"]
fn verification_profile_covers_each_pinned_artifact() {
    let root = std::path::PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").unwrap());
    let options = SessionOptions::new(false, 1).unwrap();
    // Stop immediately after the first bounded read, before runtime creation.
    let mut checks = 0;
    let cancelled = Session::load_checked(
        &root,
        options,
        || panic!("cancelled load must not start the runtime"),
        |point| {
            if point == Checkpoint::ArtifactRead {
                checks += 1;
                if checks == 3 {
                    return Err("stop after read".into());
                }
            }
            Ok(())
        },
    );
    assert!(matches!(cancelled, Err(error) if error == "stop after read"));
    let mut delayed = false;
    let session = Session::load_checked(&root, options, environment, |point| {
        if !delayed && point == Checkpoint::ArtifactRead {
            let start = std::time::Instant::now();
            let delay = std::time::Duration::from_millis(20);
            while start.elapsed() < delay {
                std::thread::sleep(delay.saturating_sub(start.elapsed()));
            }
            delayed = true;
        }
        Ok(())
    })
    .unwrap();
    let profile = serde_json::to_value(session.load_profile()).unwrap();
    let verification = &profile["verification"];
    let artifacts = verification["artifacts"].as_array().unwrap();
    assert!(delayed);
    assert!(artifacts[0]["max_check_us"].as_u64().unwrap() >= 20_000);
    let manifest = pinned_manifest();
    assert_eq!(artifacts.len(), manifest.files.len());
    let mut total = verification["other_us"].as_u64().unwrap();
    for (artifact, file) in artifacts.iter().zip(&manifest.files) {
        let counter = |name: &str| artifact[name].as_u64().unwrap();
        assert_eq!(counter("bytes"), file.bytes);
        assert_eq!(
            counter("wall_us"),
            counter("read_us") + counter("hash_us") + counter("other_us")
        );
        assert!(counter("max_read_us") <= counter("read_us"));
        assert!(counter("max_check_us") <= counter("check_us"));
        let timed = ["check_us", "path_us", "open_us", "capture_us", "close_us"]
            .into_iter()
            .map(counter)
            .sum::<u64>();
        assert!(timed <= counter("other_us"));
        if file.path == "tokenizer.json" {
            assert_eq!(counter("captured_bytes"), file.bytes);
        } else {
            assert_eq!(counter("captured_bytes"), 0);
            assert_eq!(counter("capture_us"), 0);
        }
        // EOF is also a read and starts at the length of the file.
        assert!(counter("max_read_offset") <= file.bytes);
        assert!(artifact
            .as_object()
            .unwrap()
            .values()
            .all(|value| value.is_u64()));
        total += counter("wall_us");
    }
    assert_eq!(verification["wall_us"], total);
    assert_eq!(profile["bundle_verification_ms"], total / 1000);
    println!("startup profile {profile}");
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

/// One disposable copy of the bundle, about 542 MB. Each case changes one byte
/// and puts it back.
#[test]
#[ignore = "verified local bundle, writes one disposable copy to the temporary folder"]
fn overlapped_load_rejects_every_changed_file_and_stops_when_cancelled() {
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::time::{Duration, Instant};
    struct Disposable(std::path::PathBuf);
    impl Drop for Disposable {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let source = std::path::PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").unwrap());
    let root = std::env::temp_dir().join(format!("miele-native-overlap-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let _cleanup = Disposable(root.clone());
    fs::create_dir(root.join("onnx")).unwrap();
    let files = pinned_manifest().files;
    for file in &files {
        fs::copy(source.join(&file.path), root.join(&file.path)).unwrap();
    }
    let options = SessionOptions::new(false, 1)
        .unwrap()
        .with_streamed_text_weights()
        .without_cpu_arena()
        .with_held_files();
    let (serial, options) = (options, options.with_overlapped_query_load());
    let flip = |path: &str, at: u64| {
        // Also proves that a failed or cancelled load keeps no file open.
        let mut file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(root.join(path))
            .unwrap();
        let mut byte = [0];
        file.seek(SeekFrom::Start(at)).unwrap();
        file.read_exact(&mut byte).unwrap();
        file.seek(SeekFrom::Start(at)).unwrap();
        file.write_all(&[byte[0] ^ 1]).unwrap();
    };
    for file in &files {
        for at in [0, file.bytes - 1] {
            flip(&file.path, at);
            let error = Session::load(&root, options, || {
                panic!("the runtime must not start for a changed file")
            })
            .err()
            .unwrap();
            assert!(
                error.contains("checksum mismatch") && error.ends_with(&file.path),
                "{error}"
            );
            flip(&file.path, at);
        }
    }
    // The first graph of a process takes longer, so do not count it.
    drop(Session::load(&root, options, environment).unwrap());
    // The time from the request to the return, wherever the load is by then.
    for (name, options, end) in [("serial", serial, 1000), ("overlapped", options, 500)] {
        let mut returns = Vec::new();
        for after in (0..end).step_by(20) {
            let limit = Duration::from_millis(after);
            let start = Instant::now();
            let result = Session::load_checked(&root, options, environment, |_| {
                if start.elapsed() >= limit {
                    Err("cancelled".into())
                } else {
                    Ok(())
                }
            });
            match result {
                // A finished session protects the files until it is dropped.
                Ok(session) => drop(session),
                Err(error) => {
                    assert_eq!(error, "cancelled");
                    returns.push(start.elapsed().saturating_sub(limit).as_millis());
                }
            }
            // The weights also have a mapping of their own and a thread reading it.
            for path in [&files[0].path, "onnx/model_quantized.onnx_data"] {
                flip(path, 0);
                flip(path, 0);
            }
        }
        println!("CANCEL {name}, ms to return for every 20 ms: {returns:?}");
        assert!(returns.len() >= 5);
        assert!(*returns.iter().max().unwrap() < 1000);
    }
    let error = Session::load_checked(&root, options, environment, |point| {
        if point == Checkpoint::LoadTokenizer {
            Err("cancelled".into())
        } else {
            Ok(())
        }
    })
    .err()
    .unwrap();
    assert_eq!(error, "cancelled");
    let mut session = Session::load(&root, options, environment).unwrap();
    assert!(session.still_verified());
    for file in &files {
        assert!(fs::OpenOptions::new()
            .write(true)
            .open(root.join(&file.path))
            .is_err());
    }
    let expected = Session::load(&source, serial, environment)
        .unwrap()
        .query("a red photograph")
        .unwrap();
    assert_eq!(session.query("a red photograph").unwrap(), expected);
}
