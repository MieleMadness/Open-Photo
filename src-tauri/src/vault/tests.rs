use super::*;
const PIN: &str = "123456";
fn fixture() -> (PathBuf, Arc<VaultState>, Arc<Mutex<String>>) {
    let parent =
        std::env::temp_dir().join(format!("openphoto-vault-test-{}", crypto::id().unwrap()));
    fs::create_dir(&parent).unwrap();
    let workspace = Arc::new(Mutex::new("one".to_string()));
    let owner = workspace.clone();
    let state = Arc::new(VaultState::new(
        parent.join("private-vault-v1"),
        Box::new(move || Ok(owner.lock().unwrap().clone())),
        || true,
    ));
    (parent, state, workspace)
}
fn photo(parent: &Path) -> PathBuf {
    let path = parent.join("private holiday.png");
    image::RgbImage::from_pixel(24, 16, image::Rgb([10, 20, 30]))
        .save(&path)
        .unwrap();
    path
}
#[test]
fn setup_import_ranges_lock_and_restart_keep_only_ciphertext_and_preserve_originals() {
    let (parent, state, _) = fixture();
    assert!(!state.status().unwrap().configured);
    assert!(state.list(&"0".repeat(64)).is_err());
    assert!(state.setup("123", "123").is_err());
    let grant = state.setup(PIN, PIN).unwrap();
    assert!(state.setup(PIN, PIN).is_err());
    let source = photo(&parent);
    let original = fs::read(&source).unwrap();
    let items = state.import(&grant.token, &source).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].name, "private holiday.png");
    let id = items[0].id.clone();
    let (bytes, mime, _, _, total, _) = state.media(&grant.token, &id, None).unwrap();
    assert_eq!(&*bytes, &original);
    assert_eq!(mime, "image/png");
    assert_eq!(total, original.len() as u64);
    let (range, _, start, end, _, partial) =
        state.media(&grant.token, &id, Some("bytes=3-15")).unwrap();
    assert_eq!(&*range, &original[3..16]);
    assert_eq!((start, end, partial), (3, 15, true));
    let raw = fs::read(state.root.join("state.opv")).unwrap();
    assert!(!String::from_utf8_lossy(&raw).contains("private holiday.png"));
    assert!(!raw.windows(6).any(|w| w == PIN.as_bytes()));
    let encrypted = fs::read(state.root.join(format!("{id}.opv"))).unwrap();
    assert!(!encrypted.windows(8).any(|w| w == &original[..8]));
    assert!(state.store().unwrap().object_path("../escape").is_err());
    state.lock();
    assert!(state.media(&grant.token, &id, None).is_err());
    assert!(state.import(&grant.token, &source).is_err());
    drop(state);
    let state = VaultState::new(
        parent.join("private-vault-v1"),
        Box::new(|| Ok("one".into())),
        || true,
    );
    let reopened = state.unlock(PIN).unwrap();
    assert_ne!(reopened.token, grant.token);
    assert_eq!(reopened.items[0].name, "private holiday.png");
    assert_eq!(fs::read(source).unwrap(), original);
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn wrong_pin_backoff_persists_restart_and_success_resets_it() {
    let (parent, mut state, _) = fixture();
    Arc::get_mut(&mut state).unwrap().clock = Box::new(|| 1000);
    state.setup(PIN, PIN).unwrap();
    state.lock();
    for _ in 0..5 {
        assert!(state.unlock("654321").is_err());
    }
    let attempts = state.attempts().unwrap();
    assert_eq!(attempts.failures, 5);
    assert!(attempts.until > 1000);
    drop(state);
    let mut state = VaultState::new(
        parent.join("private-vault-v1"),
        Box::new(|| Ok("one".into())),
        || true,
    );
    state.clock = Box::new(|| 1000);
    assert_eq!(state.attempts().unwrap().failures, 5);
    assert!(state.unlock(PIN).is_err());
    state
        .write_attempts(&Attempts {
            version: 1,
            failures: 5,
            until: 0,
        })
        .unwrap();
    state.unlock(PIN).unwrap();
    assert_eq!(state.attempts().unwrap().failures, 0);
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn pin_change_rewraps_atomically_invalidates_old_tokens_and_keeps_media() {
    let (parent, state, _) = fixture();
    let first = state.setup(PIN, PIN).unwrap();
    state.import(&first.token, &photo(&parent)).unwrap();
    assert!(state
        .change_pin(&first.token, PIN, "new passphrase 123", "does not match")
        .is_err());
    let next = state
        .change_pin(
            &first.token,
            PIN,
            "new passphrase 123",
            "new passphrase 123",
        )
        .unwrap();
    assert_ne!(next.token, first.token);
    assert!(state.list(&first.token).is_err());
    state.lock();
    assert!(state.unlock(PIN).is_err());
    let next = state.unlock("new passphrase 123").unwrap();
    assert_eq!(next.items.len(), 1);
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn tampered_unknown_and_racing_state_are_preserved_not_replaced() {
    let (parent, state, _) = fixture();
    let grant = state.setup(PIN, PIN).unwrap();
    let source = photo(&parent);
    let items = state.import(&grant.token, &source).unwrap();
    let object = state.store().unwrap().object_path(&items[0].id).unwrap();
    let mut raw = fs::read(&object).unwrap();
    raw[10] ^= 1;
    fs::write(&object, &raw).unwrap();
    assert!(state.media(&grant.token, &items[0].id, None).is_err());
    assert!(state
        .backup(&grant.token, &parent.join("bad.opvault"))
        .is_err());
    assert!(!parent.join("bad.opvault").exists());
    let (header, before) = state.store().unwrap().state().unwrap();
    let mut future: serde_json::Value = serde_json::from_slice(&before).unwrap();
    future["version"] = serde_json::json!(99);
    let future = serde_json::to_vec(&future).unwrap();
    fs::write(state.root.join("state.opv"), &future).unwrap();
    assert!(state.status().is_err());
    assert!(state.unlock(PIN).is_err());
    assert!(state.import(&grant.token, &source).is_err());
    assert!(state
        .store()
        .unwrap()
        .publish(&before, &header, || false)
        .is_err());
    assert_eq!(fs::read(state.root.join("state.opv")).unwrap(), future);
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn backup_restore_verifies_all_chunks_refuses_existing_vault_and_tampering() {
    let (parent, state, _) = fixture();
    let grant = state.setup(PIN, PIN).unwrap();
    let source = parent.join("private clip.mp4");
    let original = (0..(CHUNK as usize + 8192))
        .map(|i| (i % 251) as u8)
        .collect::<Vec<_>>();
    fs::write(&source, &original).unwrap();
    let items = state.import(&grant.token, &source).unwrap();
    let backup = parent.join("archive.opvault");
    state.backup(&grant.token, &backup).unwrap();
    let saved = fs::read(&backup).unwrap();
    assert!(state.backup(&grant.token, &backup).is_err());
    assert_eq!(fs::read(&backup).unwrap(), saved);
    assert!(state.restore(&backup, PIN).is_err());
    let restore_parent = parent.join("restore");
    fs::create_dir(&restore_parent).unwrap();
    let restored = VaultState::new(
        restore_parent.join("private-vault-v1"),
        Box::new(|| Ok("one".into())),
        || true,
    );
    let unlocked = restored.restore(&backup, PIN).unwrap();
    let (range, _, start, end, _, _) = restored
        .media(
            &unlocked.token,
            &items[0].id,
            Some(&format!("bytes={}-{}", CHUNK - 5, CHUNK + 5)),
        )
        .unwrap();
    assert_eq!((start, end), (CHUNK - 5, CHUNK + 5));
    assert_eq!(
        &*range,
        &original[(CHUNK - 5) as usize..=(CHUNK + 5) as usize]
    );
    assert!(restored.restore(&backup, PIN).is_err());
    drop(restored);
    let damaged = parent.join("tampered.opvault");
    let mut changed = saved;
    let last = changed.len() - 1;
    changed[last] ^= 1;
    fs::write(&damaged, changed).unwrap();
    let bad_parent = parent.join("bad-restore");
    fs::create_dir(&bad_parent).unwrap();
    let bad = VaultState::new(
        bad_parent.join("private-vault-v1"),
        Box::new(|| Ok("one".into())),
        || true,
    );
    assert!(bad.restore(&damaged, PIN).is_err());
    assert!(!bad.root.exists());
    assert_eq!(fs::read_dir(&bad_parent).unwrap().count(), 1);
    assert_eq!(fs::read(source).unwrap(), original);
    drop(bad);
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn native_idle_and_workspace_changes_revoke_direct_requests() {
    let (parent, state, workspace) = fixture();
    let first = state.setup(PIN, PIN).unwrap();
    state
        .session
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .last_activity = Instant::now() - IDLE;
    assert!(state.watchdog());
    assert!(state.list(&first.token).is_err());
    let next = state.unlock(PIN).unwrap();
    *workspace.lock().unwrap() = "two".into();
    assert!(state.watchdog());
    assert!(state.list(&next.token).is_err());
    assert!(!state.watchdog());
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn sleep_ends_access_before_the_watchdog_runs_and_cancels_a_running_unlock() {
    let (parent, mut state, _) = fixture();
    let asleep = Arc::new(AtomicU64::new(5000));
    let source = asleep.clone();
    Arc::get_mut(&mut state).unwrap().sleep = Box::new(move || source.load(Ordering::SeqCst));
    let first = state.setup(PIN, PIN).unwrap();
    assert!(!state.watchdog());
    // Timer resolution alone never locks.
    asleep.fetch_add(SLEPT - 1, Ordering::SeqCst);
    assert!(state.list(&first.token).is_ok());
    assert!(!state.watchdog());
    asleep.fetch_add(SLEPT, Ordering::SeqCst);
    assert!(state.list(&first.token).is_err());
    assert!(state.watchdog());
    assert!(!state.watchdog());

    let next = state.unlock(PIN).unwrap();
    let lease = state.lease(&next.token, true).unwrap();
    asleep.fetch_add(SLEPT, Ordering::SeqCst);
    assert!(!state.current(&lease, true));
    assert!(state.watchdog());

    // An unlock that was admitted before the computer slept cannot finish afterwards.
    let epoch = state.epoch.load(Ordering::SeqCst);
    asleep.fetch_add(SLEPT, Ordering::SeqCst);
    assert!(state.watchdog());
    assert!(state.unlock_at(PIN, epoch).is_err());
    assert!(state.unlock(PIN).is_ok());
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn a_changed_pin_keeps_the_sleep_baseline_and_a_suspended_app_locks() {
    let (parent, mut state, _) = fixture();
    let asleep = Arc::new(AtomicU64::new(0));
    let source = asleep.clone();
    Arc::get_mut(&mut state).unwrap().sleep = Box::new(move || source.load(Ordering::SeqCst));
    let first = state.setup(PIN, PIN).unwrap();
    asleep.fetch_add(SLEPT / 2, Ordering::SeqCst);
    let changed = state
        .change_pin(&first.token, PIN, "654321", "654321")
        .unwrap();
    asleep.fetch_add(SLEPT / 2, Ordering::SeqCst);
    assert!(state.list(&changed.token).is_err());

    let next = state.unlock("654321").unwrap();
    assert!(!state.watchdog());
    let now = asleep.load(Ordering::SeqCst);
    *state.checked.lock().unwrap() = Some((Instant::now() - SUSPENDED, now));
    assert!(state.watchdog());
    assert!(state.list(&next.token).is_err());
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn time_asleep_does_not_move_while_the_computer_is_awake() {
    let before = crypto::time_asleep();
    std::thread::sleep(Duration::from_millis(300));
    assert!(crypto::time_asleep().abs_diff(before) < SLEPT);
}
#[test]
fn lock_interrupts_import_before_publication_and_source_writer_and_hardlinks_are_rejected() {
    let (parent, state, _) = fixture();
    let grant = state.setup(PIN, PIN).unwrap();
    let source = photo(&parent);
    let original = fs::read(&source).unwrap();
    let writer = OpenOptions::new().write(true).open(&source).unwrap();
    assert!(state.import(&grant.token, &source).is_err());
    drop(writer);
    let linked = parent.join("linked.png");
    fs::hard_link(&source, &linked).unwrap();
    assert!(state.import(&grant.token, &linked).is_err());
    fs::remove_file(linked).unwrap();
    let store = state.store().unwrap();
    let (header, _) = store.state().unwrap();
    let object = Object {
        id: crypto::id().unwrap(),
        name: "test".into(),
        mime: "video/mp4".into(),
        bytes: original.len() as u64,
        digest: format!("{:x}", Sha256::digest(&original)),
        key: crypto::random::<32>().unwrap().to_vec(),
    };
    let destination = store.object_path(&object.id).unwrap();
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&destination)
        .unwrap();
    assert!(encrypt_file(
        &mut regular(&source, false).unwrap(),
        &mut file,
        &header.id,
        &object,
        &|| true
    )
    .is_err());
    drop(file);
    fs::remove_file(destination).unwrap();
    state.lock();
    assert!(state.import(&grant.token, &source).is_err());
    assert_eq!(fs::read(source).unwrap(), original);
    drop(store);
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn media_ranges_are_bounded_and_reject_malformed_or_exclusive_end() {
    assert_eq!(
        transfer::media_range(Some("bytes=-5"), 10, false).unwrap(),
        (5, 9, true)
    );
    assert_eq!(
        transfer::media_range(Some("bytes=3-"), 10, false).unwrap(),
        (3, 9, true)
    );
    assert_eq!(
        transfer::media_range(Some("bytes=0-"), MAX_VIDEO, true).unwrap(),
        (0, 8 * 1024 * 1024 - 1, true)
    );
    for range in [
        "bytes=10-",
        "bytes=5-2",
        "bytes=-0",
        "bytes=0-1,3-4",
        "bytes=abc-",
        "items=0-1",
    ] {
        assert!(transfer::media_range(Some(range), 10, false).is_err());
    }
}
#[test]
fn process_lease_refuses_a_second_writer_without_touching_stored_data() {
    let (parent, state, _) = fixture();
    state.setup(PIN, PIN).unwrap();
    let before = fs::read(state.root.join("state.opv")).unwrap();
    let other = VaultState::new(state.root.clone(), Box::new(|| Ok("one".into())), || true);
    assert!(other.status().is_err());
    assert!(other.unlock(PIN).is_err());
    assert_eq!(fs::read(state.root.join("state.opv")).unwrap(), before);
    drop(other);
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn locking_a_running_import_discards_unpublished_work_and_keeps_the_original() {
    let (parent, state, _) = fixture();
    state.setup(PIN, PIN).unwrap();
    let source = parent.join("running.mp4");
    let original = vec![19; CHUNK as usize * 2 + 10];
    fs::write(&source, &original).unwrap();
    state.lock();
    drop(state);
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (continue_tx, continue_rx) = std::sync::mpsc::channel();
    let continue_rx = Mutex::new(continue_rx);
    let remaining = Arc::new(AtomicU64::new(u64::MAX));
    let counter = remaining.clone();
    let state = Arc::new(VaultState::new(
        parent.join("private-vault-v1"),
        Box::new(move || {
            if counter.fetch_sub(1, Ordering::SeqCst) == 1 {
                entered_tx.send(()).unwrap();
                continue_rx.lock().unwrap().recv().unwrap();
            }
            Ok("one".into())
        }),
        || true,
    ));
    let grant = state.unlock(PIN).unwrap();
    remaining.store(4, Ordering::SeqCst);
    let worker = state.clone();
    let path = source.clone();
    let token = grant.token.clone();
    let join = std::thread::spawn(move || worker.import(&token, &path));
    entered_rx.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(OpenOptions::new().write(true).open(&source).is_err());
    state.lock();
    continue_tx.send(()).unwrap();
    assert!(join.join().unwrap().is_err());
    let next = state.unlock(PIN).unwrap();
    assert!(next.items.is_empty());
    assert_eq!(fs::read(&source).unwrap(), original);
    assert_eq!(fs::read_dir(&state.root).unwrap().count(), 2);
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn unavailable_or_locked_windows_session_revokes_keys_and_never_serves_media() {
    let (parent, mut state, _) = fixture();
    let unlocked = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let signal = unlocked.clone();
    Arc::get_mut(&mut state).unwrap().screen = Box::new(move || signal.load(Ordering::SeqCst));
    let grant = state.setup(PIN, PIN).unwrap();
    let items = state.import(&grant.token, &photo(&parent)).unwrap();
    unlocked.store(false, Ordering::SeqCst);
    assert!(state.watchdog());
    assert!(state.session.lock().unwrap().is_none());
    assert!(state.media(&grant.token, &items[0].id, None).is_err());
    assert!(state.unlock(PIN).is_err());
    unlocked.store(true, Ordering::SeqCst);
    state.unlock(PIN).unwrap();
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn replacing_ciphertext_with_another_valid_item_never_returns_the_wrong_plaintext() {
    let (parent, state, _) = fixture();
    let grant = state.setup(PIN, PIN).unwrap();
    let first = photo(&parent);
    let second = parent.join("another private.png");
    fs::copy(&first, &second).unwrap();
    state.import(&grant.token, &first).unwrap();
    let items = state.import(&grant.token, &second).unwrap();
    let store = state.store().unwrap();
    fs::copy(
        store.object_path(&items[1].id).unwrap(),
        store.object_path(&items[0].id).unwrap(),
    )
    .unwrap();
    assert!(state.media(&grant.token, &items[0].id, None).is_err());
    assert!(state.media(&grant.token, &items[1].id, None).is_ok());
    drop(store);
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn directory_junctions_and_unknown_attempt_formats_are_not_followed_or_repaired() {
    let (parent, state, _) = fixture();
    let target = parent.join("outside");
    fs::create_dir(&target).unwrap();
    use std::os::windows::process::CommandExt;
    let output = std::process::Command::new("cmd.exe")
        .args(["/c", "mklink", "/J"])
        .arg(&state.root)
        .arg(&target)
        .creation_flags(0x08000000)
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(state.status().is_err());
    assert!(state.setup(PIN, PIN).is_err());
    assert!(fs::read_dir(&target).unwrap().next().is_none());
    fs::remove_dir(&state.root).unwrap();
    let future = br#"{"version":99,"failures":0,"until":0}"#;
    fs::write(parent.join("vault-attempts-v1.json"), future).unwrap();
    assert!(state.status().is_err());
    assert!(state.setup(PIN, PIN).is_err());
    assert_eq!(
        fs::read(parent.join("vault-attempts-v1.json")).unwrap(),
        future
    );
    assert!(!state.root.exists());
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn failed_closed_file_verification_cannot_publish_and_success_preserves_no_overwrite() {
    let (parent, state, _) = fixture();
    let destination = parent.join("verified.opv");
    let mut output = crate::safe_output::StagedOutput::new(&destination).unwrap();
    output
        .file()
        .write_all(b"opaque ciphertext fixture")
        .unwrap();
    assert!(output
        .verify_closed(|_| Err("injected verification failure".into()))
        .is_err());
    assert!(output.commit().is_err());
    assert!(!destination.exists());
    let mut output = crate::safe_output::StagedOutput::new(&destination).unwrap();
    output
        .file()
        .write_all(b"opaque ciphertext fixture")
        .unwrap();
    output
        .verify_closed(|path| {
            assert_eq!(fs::read(path).unwrap(), b"opaque ciphertext fixture");
            Ok(())
        })
        .unwrap();
    fs::write(&destination, b"racing existing output").unwrap();
    assert!(output.commit().is_err());
    assert_eq!(fs::read(&destination).unwrap(), b"racing existing output");
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn authenticated_protocol_has_no_store_range_headers_and_revokes_old_urls() {
    let (parent, state, _) = fixture();
    let grant = state.setup(PIN, PIN).unwrap();
    let source = photo(&parent);
    let original = fs::read(&source).unwrap();
    let items = state.import(&grant.token, &source).unwrap();
    let url = format!("http://vault.localhost/{}/{}", grant.token, items[0].id);
    let request = |method: &str, range: &str, origin: &str| {
        tauri::http::Request::builder()
            .method(method)
            .uri(&url)
            .header("Origin", origin)
            .header("Range", range)
            .body(vec![])
            .unwrap()
    };
    let response = transfer::response(
        &state,
        request("GET", "bytes=2-9", "http://tauri.localhost"),
    );
    if !available() {
        assert_eq!(response.status(), 404);
        drop(state);
        fs::remove_dir_all(parent).unwrap();
        return;
    }
    assert_eq!(response.status(), 206);
    assert_eq!(response.headers()["Cache-Control"], "no-store, max-age=0");
    assert_eq!(response.headers()["Referrer-Policy"], "no-referrer");
    assert_eq!(response.headers()["Content-Type"], "image/png");
    assert_eq!(response.body(), &original[2..10]);
    let invalid = transfer::response(
        &state,
        request("GET", "bytes=999999-", "http://tauri.localhost"),
    );
    assert_eq!(invalid.status(), 416);
    assert_eq!(
        invalid.headers()["Content-Range"],
        format!("bytes */{}", original.len())
    );
    assert_eq!(
        transfer::response(
            &state,
            request("GET", "bytes=0-10", "https://untrusted.example")
        )
        .status(),
        404
    );
    let head = transfer::response(
        &state,
        request("HEAD", "bytes=0-10", "http://tauri.localhost"),
    );
    assert_eq!(head.status(), 206);
    assert!(head.body().is_empty());
    assert_eq!(head.headers()["Content-Length"], "11");
    state.lock();
    let replay = transfer::response(
        &state,
        request("GET", "bytes=0-10", "http://tauri.localhost"),
    );
    assert_eq!(replay.status(), 404);
    assert!(replay.body().is_empty());
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn complete_vault_publication_never_replaces_a_racing_destination() {
    let (parent, state, _) = fixture();
    let staged = staged_directory(&parent).unwrap();
    fs::write(staged.0.join("state.opv"), b"encrypted fixture state").unwrap();
    fs::create_dir(&state.root).unwrap();
    fs::write(state.root.join("preserve.opv"), b"existing vault fixture").unwrap();
    assert!(publish_directory(&staged, &state.root, || false).is_err());
    assert_eq!(
        fs::read(state.root.join("preserve.opv")).unwrap(),
        b"existing vault fixture"
    );
    assert!(staged.0.join("state.opv").exists());
    drop(staged);
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn poisoned_session_is_revoked_and_cleared_without_resetting_encrypted_storage() {
    let (parent, state, _) = fixture();
    let grant = state.setup(PIN, PIN).unwrap();
    let before = fs::read(state.root.join("state.opv")).unwrap();
    let worker = state.clone();
    assert!(std::thread::spawn(move || {
        let _guard = worker.session.lock().unwrap();
        panic!("injected vault session failure");
    })
    .join()
    .is_err());
    assert!(state.watchdog());
    let slot = state
        .session
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    assert!(slot.is_none());
    drop(slot);
    assert!(state.list(&grant.token).is_err());
    assert_eq!(fs::read(state.root.join("state.opv")).unwrap(), before);
    drop(state);
    let restarted = VaultState::new(
        parent.join("private-vault-v1"),
        Box::new(|| Ok("one".into())),
        || true,
    );
    restarted.unlock(PIN).unwrap();
    drop(restarted);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn concurrent_metadata_snapshots_and_publication_preserve_complete_versions_and_media_locks() {
    let (parent, state, _) = fixture();
    let path = parent.join("metadata.opv");
    let first = vec![17; 4096];
    let second = vec![29; 4096];
    fs::write(&path, &first).unwrap();
    let start = Arc::new(std::sync::Barrier::new(5));
    let mut readers = vec![];
    for _ in 0..4 {
        let path = path.clone();
        let start = start.clone();
        let first = first.clone();
        let second = second.clone();
        readers.push(std::thread::spawn(move || {
            start.wait();
            for _ in 0..50 {
                let snapshot = read_bounded(&path, 4096).unwrap();
                assert!(snapshot == first || snapshot == second);
            }
        }));
    }
    start.wait();
    for index in 0..25 {
        replace(&path, if index % 2 == 0 { &second } else { &first }).unwrap();
    }
    for reader in readers {
        reader.join().unwrap();
    }
    let snapshot = read_bounded(&path, 4096).unwrap();
    replace(&path, &first).unwrap();
    assert_eq!(snapshot, second);
    let media = regular(&path, false).unwrap();
    assert!(fs::rename(&path, parent.join("moved.opv")).is_err());
    assert!(OpenOptions::new().write(true).open(&path).is_err());
    drop(media);
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn atomic_publication_retries_only_bounded_windows_conditions_and_observes_cancellation() {
    let mut calls = 0;
    assert!(atomic_until(&|| false, || {
        calls += 1;
        if calls < 3 {
            Err(std::io::Error::from_raw_os_error(5))
        } else {
            Ok(())
        }
    })
    .is_ok());
    assert_eq!(calls, 3);
    let mut calls = 0;
    assert!(atomic_until(&|| false, || {
        calls += 1;
        Err::<(), _>(std::io::Error::from_raw_os_error(183))
    })
    .is_err());
    assert_eq!(calls, 1);
    let mut calls = 0;
    assert!(atomic_until(&|| false, || {
        calls += 1;
        Err::<(), _>(std::io::Error::from_raw_os_error(32))
    })
    .is_err());
    assert_eq!(calls, 7);
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let mut calls = 0;
    let result = atomic_until(&|| cancelled.load(Ordering::SeqCst), || {
        calls += 1;
        cancelled.store(true, Ordering::SeqCst);
        Err::<(), _>(std::io::Error::from_raw_os_error(5))
    });
    assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::Interrupted);
    assert_eq!(calls, 1);
}

#[test]
fn queued_authentication_cannot_cross_a_lock_generation() {
    let (parent, state, _) = fixture();
    let expected = state.epoch.load(Ordering::SeqCst);
    let gate = state.operation.lock().unwrap();
    let worker = state.clone();
    let queued = std::thread::spawn(move || worker.setup_at(PIN, PIN, expected));
    state.lock();
    drop(gate);
    assert!(queued.join().unwrap().is_err());
    assert!(!state.root.exists());
    state.setup(PIN, PIN).unwrap();
    let expected = state.epoch.load(Ordering::SeqCst);
    let gate = state.operation.lock().unwrap();
    let worker = state.clone();
    let queued = std::thread::spawn(move || worker.unlock_at(PIN, expected));
    state.lock();
    drop(gate);
    assert!(queued.join().unwrap().is_err());
    assert!(state.session.lock().unwrap().is_none());
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}
#[test]
fn obsolete_revocations_cannot_remove_a_replacement_session() {
    let (parent, state, _) = fixture();
    let old = state.setup(PIN, PIN).unwrap();
    let notice = state.lock_notice();
    let fresh = state.unlock(PIN).unwrap();
    assert!(fresh.epoch > notice.through_epoch);
    assert!(state.revoke_if(old.epoch).is_none());
    assert!(state.revoke_token(&old.token).is_none());
    assert!(state.list(&fresh.token).is_ok());
    assert_eq!(
        state.revoke_token(&fresh.token).unwrap().through_epoch,
        fresh.epoch
    );
    assert!(state.list(&fresh.token).is_err());
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn delayed_workspace_validation_cannot_revoke_a_new_session() {
    for mode in 0..3 {
        let (parent, mut state, _) = fixture();
        let armed = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let pause = armed.clone();
        let (entered, wait) = std::sync::mpsc::channel();
        let (resume, resumed) = std::sync::mpsc::channel();
        let resumed = Mutex::new(resumed);
        Arc::get_mut(&mut state).unwrap().authority = Box::new(move || {
            if pause.swap(false, Ordering::SeqCst) {
                entered.send(()).unwrap();
                resumed.lock().unwrap().recv().unwrap();
                return Ok("obsolete-workspace".into());
            }
            Ok("one".into())
        });
        let old = state.setup(PIN, PIN).unwrap();
        let lease = state.lease(&old.token, false).unwrap();
        armed.store(true, Ordering::SeqCst);
        let worker = state.clone();
        let observer = std::thread::spawn(move || match mode {
            0 => assert!(!worker.current(&lease, false)),
            1 => assert!(worker.lease(&old.token, false).is_err()),
            _ => assert!(worker.watchdog_notice().is_none()),
        });
        wait.recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        state.lock();
        let fresh = state.unlock(PIN).unwrap();
        resume.send(()).unwrap();
        observer.join().unwrap();
        assert!(state.list(&fresh.token).is_ok());
        drop(state);
        fs::remove_dir_all(parent).unwrap();
    }
}

#[test]
fn queued_restore_cannot_publish_after_lock() {
    let (parent, source_state, _) = fixture();
    let grant = source_state.setup(PIN, PIN).unwrap();
    let source = parent.join("valid.opvault");
    source_state.backup(&grant.token, &source).unwrap();
    let state = Arc::new(VaultState::new(
        parent.join("restored"),
        Box::new(|| Ok("one".into())),
        || true,
    ));
    let expected = state.epoch.load(Ordering::SeqCst);
    let gate = state.operation.lock().unwrap();
    let worker = state.clone();
    let queued = std::thread::spawn(move || worker.restore_at(&source, PIN, expected));
    state.lock();
    drop(gate);
    assert!(queued.join().unwrap().is_err());
    assert!(!state.root.exists());
    assert!(state.session.lock().unwrap().is_none());
    drop(state);
    drop(source_state);
    fs::remove_dir_all(parent).unwrap();
}

#[path = "crash_tests.rs"]
pub(super) mod crash;

#[test]
fn persistent_metadata_sharing_denial_preserves_catalog_pin_and_source() {
    let (parent, state, _) = fixture();
    let grant = state.setup(PIN, PIN).unwrap();
    let source = photo(&parent);
    let original = fs::read(&source).unwrap();
    let header_path = state.root.join("state.opv");
    let before = fs::read(&header_path).unwrap();
    let held = regular(&header_path, false).unwrap();
    assert!(state.import(&grant.token, &source).is_err());
    assert_eq!(fs::read(&header_path).unwrap(), before);
    assert!(state.list(&grant.token).unwrap().is_empty());
    assert_eq!(fs::read(&source).unwrap(), original);
    assert!(state
        .change_pin(&grant.token, PIN, "987654", "987654")
        .is_err());
    assert_eq!(fs::read(&header_path).unwrap(), before);
    assert_eq!(fs::read_dir(&state.root).unwrap().count(), 2); // state + process lease, no orphan from handled failure.
    drop(held);
    let items = state.import(&grant.token, &source).unwrap();
    assert_eq!(items.len(), 1);
    state.lock();
    assert!(state.unlock(PIN).is_ok());
    assert_eq!(fs::read(source).unwrap(), original);
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn image_headers_determine_private_mime_and_unsupported_disguised_formats_are_refused() {
    let (parent, state, _) = fixture();
    let grant = state.setup(PIN, PIN).unwrap();
    let image = image::RgbImage::from_pixel(24, 16, image::Rgb([10, 20, 30]));
    for (name, format, mime) in [
        ("actually-png.jpg", image::ImageFormat::Png, "image/png"),
        ("actually-jpeg.png", image::ImageFormat::Jpeg, "image/jpeg"),
        ("actually-bmp.webp", image::ImageFormat::Bmp, "image/bmp"),
    ] {
        let source = parent.join(name);
        image.save_with_format(&source, format).unwrap();
        let original = fs::read(&source).unwrap();
        let items = state.import(&grant.token, &source).unwrap();
        let item = items.last().unwrap();
        assert_eq!(item.name, name);
        assert_eq!(item.mime, mime);
        let (bytes, actual, ..) = state.media(&grant.token, &item.id, None).unwrap();
        assert_eq!(actual, mime);
        assert_eq!(&*bytes, &original);
        if available() {
            let response = transfer::response(
                &state,
                tauri::http::Request::builder()
                    .uri(format!(
                        "http://vault.localhost/{}/{}",
                        grant.token, item.id
                    ))
                    .body(vec![])
                    .unwrap(),
            );
            assert_eq!(response.status(), 200);
            assert_eq!(response.headers()["Content-Type"], mime);
            assert_eq!(response.body(), &original);
        }
        assert_eq!(fs::read(source).unwrap(), original);
    }
    let before = fs::read(state.root.join("state.opv")).unwrap();
    let files_before = fs::read_dir(&state.root).unwrap().count();
    let disguised = parent.join("unsupported-tiff.png");
    image
        .save_with_format(&disguised, image::ImageFormat::Tiff)
        .unwrap();
    let original = fs::read(&disguised).unwrap();
    assert!(state.import(&grant.token, &disguised).is_err());
    let malformed = parent.join("not-an-image.jpg");
    fs::write(&malformed, b"invalid image fixture").unwrap();
    assert!(state.import(&grant.token, &malformed).is_err());
    assert_eq!(fs::read(state.root.join("state.opv")).unwrap(), before);
    assert_eq!(fs::read_dir(&state.root).unwrap().count(), files_before);
    assert_eq!(fs::read(disguised).unwrap(), original);
    assert_eq!(fs::read(malformed).unwrap(), b"invalid image fixture");
    let backup = parent.join("image-types.opvault");
    state.backup(&grant.token, &backup).unwrap();
    let restored = VaultState::new(
        parent.join("restored"),
        Box::new(|| Ok("one".into())),
        || true,
    );
    let restored_grant = restored.restore(&backup, PIN).unwrap();
    assert_eq!(
        restored_grant
            .items
            .iter()
            .map(|item| item.mime.as_str())
            .collect::<Vec<_>>(),
        vec!["image/png", "image/jpeg", "image/bmp"]
    );
    drop(restored);
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn credential_budget_counts_utf8_bytes_and_unicode_scalars_consistently() {
    for value in ["é".repeat(128), "😀".repeat(64)] {
        assert!(validate_credential(&value).is_ok());
    }
    for value in ["é".repeat(129), "😀".repeat(65)] {
        assert!(validate_credential(&value)
            .unwrap_err()
            .contains("too long"));
    }
    assert!(validate_credential(&"😀".repeat(11)).is_err());
    assert!(validate_credential(&"😀".repeat(12)).is_ok());
}

#[test]
fn closed_backup_verification_refuses_tampering_and_cancellation_before_publication() {
    let (parent, state, _) = fixture();
    let grant = state.setup(PIN, PIN).unwrap();
    let source = parent.join("two-chunk.mp4");
    let original = vec![42; (CHUNK + 17) as usize];
    fs::write(&source, &original).unwrap();
    state.import(&grant.token, &source).unwrap();
    state.import(&grant.token, &photo(&parent)).unwrap();
    let backup = parent.join("valid.opvault");
    state.backup(&grant.token, &backup).unwrap();
    let saved = fs::read(&backup).unwrap();
    let lease = state.lease(&grant.token, false).unwrap();
    let (header, raw) = state.store().unwrap().state().unwrap();
    let catalog = catalog(&header, &lease.master).unwrap();
    transfer::verify_backup(&backup, &raw, &header.id, &catalog, &|| false).unwrap();
    let mut variants = Vec::new();
    for offset in [0, 8, 12, 12 + raw.len() + 8, saved.len() - 1] {
        let mut damaged = saved.clone();
        damaged[offset] ^= 1;
        variants.push(damaged);
    }
    variants.push(saved[..saved.len() - 1].to_vec());
    let mut appended = saved.clone();
    appended.push(0);
    variants.push(appended);
    for (index, damaged) in variants.iter().enumerate() {
        let destination = parent.join(format!("refused-{index}.opvault"));
        let mut staged = crate::safe_output::StagedOutput::new(&destination).unwrap();
        staged.file().write_all(damaged).unwrap();
        assert!(staged
            .verify_closed(|path| transfer::verify_backup(
                path,
                &raw,
                &header.id,
                &catalog,
                &|| false
            ))
            .is_err());
        assert!(staged.commit().is_err());
        assert!(!destination.exists());
    }
    let destination = parent.join("cancelled.opvault");
    let mut staged = crate::safe_output::StagedOutput::new(&destination).unwrap();
    staged.file().write_all(&saved).unwrap();
    let checks = std::sync::atomic::AtomicUsize::new(0);
    assert!(staged
        .verify_closed(
            |path| transfer::verify_backup(path, &raw, &header.id, &catalog, &|| checks
                .fetch_add(1, Ordering::SeqCst)
                >= 3)
        )
        .is_err());
    assert!(staged.commit().is_err());
    assert!(!destination.exists());
    let object_path = state
        .store()
        .unwrap()
        .object_path(&catalog.items[0].id)
        .unwrap();
    let stored = fs::read(&object_path).unwrap();
    let mut damaged = stored.clone();
    let last = damaged.len() - 1;
    damaged[last] ^= 1;
    fs::write(&object_path, &damaged).unwrap();
    let refused = parent.join("bad-source.opvault");
    assert!(state.backup(&grant.token, &refused).is_err());
    assert!(!refused.exists());
    fs::write(&object_path, stored).unwrap();
    assert_eq!(fs::read(&backup).unwrap(), saved);
    assert_eq!(fs::read(source).unwrap(), original);
    drop(state);
    fs::remove_dir_all(parent).unwrap();
}

/// Unpublished decrypted files beside a destination.
fn unfinished_copies(parent: &Path) -> Vec<PathBuf> {
    fs::read_dir(parent)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(".openphoto-")
        })
        .collect()
}
fn damaged_state_files(root: &Path) -> Vec<Vec<u8>> {
    fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("state-damaged-")
        })
        .map(|path| fs::read(path).unwrap())
        .collect()
}
/// Remove a fixture after checking that the test stayed small.
fn finish(parent: PathBuf) {
    fn size(path: &Path) -> u64 {
        fs::read_dir(path)
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                let metadata = entry.metadata().unwrap();
                if metadata.is_dir() {
                    size(&entry.path())
                } else {
                    metadata.len()
                }
            })
            .sum()
    }
    assert!(size(&parent) <= 16 * 1024 * 1024, "fixture grew too large");
    fs::remove_dir_all(parent).unwrap();
}
/// A two-chunk synthetic video, just over 1 MB.
fn clip(parent: &Path) -> (PathBuf, Vec<u8>) {
    let path = parent.join("private clip.mp4");
    let bytes: Vec<u8> = (0..CHUNK as usize + 4096)
        .map(|i| (i % 249) as u8)
        .collect();
    fs::write(&path, &bytes).unwrap();
    (path, bytes)
}
fn vault_at(root: PathBuf) -> VaultState {
    VaultState::new(root, Box::new(|| Ok("one".into())), || true)
}
fn current_epoch(state: &VaultState) -> u64 {
    state.epoch.load(Ordering::SeqCst)
}

#[test]
fn export_saves_exact_bytes_and_refuses_unsafe_or_existing_destinations() {
    let (parent, state, _) = fixture();
    let grant = state.setup(PIN, PIN).unwrap();
    let (source, original) = clip(&parent);
    let id = state.import(&grant.token, &source).unwrap()[0].id.clone();
    let before = fs::read(state.root.join("state.opv")).unwrap();
    let saved = parent.join("saved clip.mp4");
    state.export(&grant.token, &id, &saved).unwrap();
    assert_eq!(fs::read(&saved).unwrap(), original);
    // Writable and deletable like any other file the user owns.
    drop(OpenOptions::new().write(true).open(&saved).unwrap());

    let taken = parent.join("taken.mp4");
    fs::write(&taken, b"existing file").unwrap();
    assert!(state.export(&grant.token, &id, &taken).is_err());
    assert_eq!(fs::read(&taken).unwrap(), b"existing file");
    let inside = state.root.join("plain.mp4");
    assert!(state.export(&grant.token, &id, &inside).is_err());
    assert!(!inside.exists());
    for name in [
        "clip.mp4:stream",
        "NUL",
        "com1.mp4",
        "trailing.",
        "trailing ",
    ] {
        assert!(!items::ordinary_name(name), "{name}");
        assert!(state.export(&grant.token, &id, &parent.join(name)).is_err());
    }
    for name in [
        "private holiday.png",
        "Ünïcode 写真.jpg",
        "console.png",
        "com10.png",
    ] {
        assert!(items::ordinary_name(name), "{name}");
    }
    let absent = parent.join("absent folder").join("clip.mp4");
    assert!(state.export(&grant.token, &id, &absent).is_err());
    let other = parent.join("other.mp4");
    assert!(state.export(&grant.token, &"0".repeat(32), &other).is_err());
    assert!(state.export(&"0".repeat(64), &id, &other).is_err());
    state.lock();
    assert!(state.export(&grant.token, &id, &other).is_err());
    assert!(!other.exists());
    assert!(unfinished_copies(&parent).is_empty());
    assert_eq!(fs::read(state.root.join("state.opv")).unwrap(), before);
    assert_eq!(fs::read(source).unwrap(), original);
    drop(state);
    finish(parent);
}

#[test]
fn export_of_tampered_or_missing_media_never_creates_a_plaintext_file() {
    let (parent, state, _) = fixture();
    let grant = state.setup(PIN, PIN).unwrap();
    let (source, _) = clip(&parent);
    let id = state.import(&grant.token, &source).unwrap()[0].id.clone();
    let object = state.store().unwrap().object_path(&id).unwrap();
    let stored = fs::read(&object).unwrap();
    let saved = parent.join("saved.mp4");
    let mut late = stored.clone();
    *late.last_mut().unwrap() ^= 1;
    for damaged in [late, stored[..stored.len() - 1].to_vec()] {
        fs::write(&object, damaged).unwrap();
        assert!(state.export(&grant.token, &id, &saved).is_err());
        assert!(!saved.exists());
        assert!(unfinished_copies(&parent).is_empty());
    }
    fs::remove_file(&object).unwrap();
    assert!(state.export(&grant.token, &id, &saved).is_err());
    assert!(!saved.exists());
    drop(state);
    finish(parent);
}

#[test]
fn cancel_lock_and_workspace_change_at_every_export_check_leave_no_plaintext() {
    for mode in ["cancel", "lock", "workspace"] {
        let (parent, mut state, _) = fixture();
        let countdown = Arc::new(AtomicU64::new(0));
        let owner = Arc::new(std::sync::OnceLock::<std::sync::Weak<VaultState>>::new());
        let (remaining, target) = (countdown.clone(), owner.clone());
        Arc::get_mut(&mut state).unwrap().authority = Box::new(move || {
            if remaining.load(Ordering::SeqCst) > 0 && remaining.fetch_sub(1, Ordering::SeqCst) == 1
            {
                let state = target.get().unwrap().upgrade().unwrap();
                match mode {
                    "cancel" => {
                        state.work_epoch.fetch_add(1, Ordering::SeqCst);
                    }
                    "lock" => {
                        state.lock();
                    }
                    _ => return Ok("two".into()),
                }
            }
            Ok("one".into())
        });
        assert!(owner.set(Arc::downgrade(&state)).is_ok());
        let mut grant = state.setup(PIN, PIN).unwrap();
        let source = photo(&parent);
        let original = fs::read(&source).unwrap();
        let id = state.import(&grant.token, &source).unwrap()[0].id.clone();
        let saved = parent.join("saved.png");
        let mut interrupted = 0;
        // The first check only admits the request. Stop once every later one was interrupted.
        for check in 2..64 {
            countdown.store(check, Ordering::SeqCst);
            let result = state.export(&grant.token, &id, &saved);
            countdown.store(0, Ordering::SeqCst);
            assert!(unfinished_copies(&parent).is_empty(), "{mode} at {check}");
            if result.is_ok() {
                assert_eq!(fs::read(&saved).unwrap(), original);
                break;
            }
            assert!(!saved.exists(), "{mode} at {check}");
            interrupted += 1;
            if mode != "cancel" {
                assert!(state.list(&grant.token).is_err());
                grant = state.unlock(PIN).unwrap();
            }
        }
        assert!(interrupted >= 6, "{mode} reached {interrupted} checks");
        assert!(saved.exists());
        drop(state);
        finish(parent);
    }
}

#[test]
fn removal_works_for_healthy_damaged_and_missing_items_and_keeps_originals() {
    let (parent, state, _) = fixture();
    let grant = state.setup(PIN, PIN).unwrap();
    let source = photo(&parent);
    let original = fs::read(&source).unwrap();
    for _ in 0..4 {
        state.import(&grant.token, &source).unwrap();
    }
    let ids: Vec<String> = state
        .list(&grant.token)
        .unwrap()
        .iter()
        .map(|item| item.id.clone())
        .collect();
    let store = state.store().unwrap();
    let path = |id: &str| store.object_path(id).unwrap();
    // An unlisted object without a removal record is never reclaimed.
    let orphan = path(&"a".repeat(32));
    fs::write(&orphan, b"unlisted fixture").unwrap();
    fs::write(path(&ids[1]), b"damaged fixture").unwrap();
    fs::remove_file(path(&ids[2])).unwrap();
    assert!(state.remove(&"0".repeat(64), &ids[0]).is_err());
    assert!(state.remove(&grant.token, &"b".repeat(32)).is_err());
    assert_eq!(state.list(&grant.token).unwrap().len(), 4);
    for (index, id) in ids[..3].iter().enumerate() {
        let left = state.remove(&grant.token, id).unwrap();
        assert_eq!(left.len(), 3 - index);
        assert!(!path(id).exists());
        assert!(store.copy_is_current(left.len()));
        assert!(!state.root.join("removals.opv").exists());
    }
    let (bytes, ..) = state.media(&grant.token, &ids[3], None).unwrap();
    assert_eq!(&*bytes, &original);
    assert!(orphan.exists());
    assert_eq!(fs::read(&source).unwrap(), original);

    // A file still in use is deleted at the next unlock.
    let held = regular(&path(&ids[3]), false).unwrap();
    assert!(state.remove(&grant.token, &ids[3]).unwrap().is_empty());
    assert!(path(&ids[3]).exists());
    assert!(state.root.join("removals.opv").exists());
    drop(held);
    state.lock();
    assert!(state.unlock(PIN).unwrap().items.is_empty());
    assert!(!path(&ids[3]).exists());
    assert!(!state.root.join("removals.opv").exists());
    assert!(orphan.exists());
    assert_eq!(fs::read(source).unwrap(), original);
    drop(store);
    drop(state);
    finish(parent);
}

#[test]
fn refused_removal_keeps_the_item_and_a_replaced_record_deletes_nothing_listed() {
    let (parent, state, _) = fixture();
    let grant = state.setup(PIN, PIN).unwrap();
    let source = photo(&parent);
    let id = state.import(&grant.token, &source).unwrap()[0].id.clone();
    let before = fs::read(state.root.join("state.opv")).unwrap();
    let held = regular(&state.root.join("state.opv"), false).unwrap();
    assert!(state.remove(&grant.token, &id).is_err());
    drop(held);
    assert_eq!(fs::read(state.root.join("state.opv")).unwrap(), before);
    assert!(!state.root.join("removals.opv").exists());
    // A record naming a listed item, or one this vault did not seal, deletes nothing.
    let lease = state.lease(&grant.token, false).unwrap();
    let store = state.store().unwrap();
    let (header, _) = store.state().unwrap();
    store
        .set_removals(&header.id, &lease.master, std::slice::from_ref(&id))
        .unwrap();
    state.lock();
    let grant = state.unlock(PIN).unwrap();
    assert!(state.media(&grant.token, &id, None).is_ok());
    let orphan = store.object_path(&"c".repeat(32)).unwrap();
    fs::write(&orphan, b"unlisted fixture").unwrap();
    store
        .set_removals(&header.id, &[7; 32], &["c".repeat(32)])
        .unwrap();
    state.lock();
    state.unlock(PIN).unwrap();
    assert!(orphan.exists());
    drop(store);
    drop(state);
    finish(parent);
}

#[test]
fn damaged_items_are_listed_and_only_a_confirmed_partial_backup_omits_them() {
    let (parent, state, _) = fixture();
    let grant = state.setup(PIN, PIN).unwrap();
    let source = photo(&parent);
    let original = fs::read(&source).unwrap();
    for name in ["healthy.png", "damaged.png", "missing.png"] {
        let path = parent.join(name);
        fs::copy(&source, &path).unwrap();
        state.import(&grant.token, &path).unwrap();
    }
    let ids: Vec<String> = state
        .list(&grant.token)
        .unwrap()
        .iter()
        .map(|item| item.id.clone())
        .collect();
    let complete = parent.join("complete.opvault");
    assert!(state
        .backup_omitting(&grant.token, &complete, &[])
        .unwrap()
        .is_empty());
    let store = state.store().unwrap();
    let object = store.object_path(&ids[1]).unwrap();
    let mut stored = fs::read(&object).unwrap();
    stored[12] ^= 1;
    fs::write(&object, stored).unwrap();
    fs::remove_file(store.object_path(&ids[2]).unwrap()).unwrap();

    let backup = parent.join("partial.opvault");
    let first = std::slice::from_ref(&ids[1]);
    for omit in [&[] as &[String], first] {
        let damaged = state.backup_omitting(&grant.token, &backup, omit).unwrap();
        let found: Vec<(&str, bool)> = damaged
            .iter()
            .map(|item| (item.id.as_str(), item.missing))
            .collect();
        assert_eq!(
            found,
            vec![(ids[1].as_str(), false), (ids[2].as_str(), true)]
        );
        assert!(!backup.exists());
    }
    // A healthy or unknown item can never be left out.
    assert!(state.backup_omitting(&grant.token, &backup, &ids).is_err());
    assert!(state
        .backup_omitting(&grant.token, &backup, &["d".repeat(32)])
        .is_err());
    assert!(!backup.exists());
    let before = fs::read(state.root.join("state.opv")).unwrap();
    assert!(state
        .backup_omitting(&grant.token, &backup, &ids[1..])
        .unwrap()
        .is_empty());
    assert_eq!(fs::read(state.root.join("state.opv")).unwrap(), before);

    let restored = vault_at(parent.join("restored-partial"));
    let unlocked = restored.restore(&backup, PIN).unwrap();
    assert_eq!(unlocked.items.len(), 1);
    assert_eq!(unlocked.items[0].name, "healthy.png");
    assert_eq!(unlocked.omitted, ["damaged.png", "missing.png"]);
    let (bytes, ..) = restored.media(&unlocked.token, &ids[0], None).unwrap();
    assert_eq!(&*bytes, &original);
    assert!(restored.store().unwrap().copy_is_current(1));
    drop(restored);

    // Complete vaults and backups keep the original catalog encoding.
    let (header, _) = store.state().unwrap();
    let lease = state.lease(&grant.token, false).unwrap();
    let plain = open_catalog(&header, &lease.master).unwrap();
    assert!(!String::from_utf8_lossy(&plain).contains("omitted"));
    let restored = vault_at(parent.join("restored-complete"));
    let unlocked = restored.restore(&complete, PIN).unwrap();
    assert_eq!(unlocked.items.len(), 3);
    assert!(unlocked.omitted.is_empty());
    drop(restored);

    fs::remove_file(store.object_path(&ids[0]).unwrap()).unwrap();
    let nothing = parent.join("nothing.opvault");
    assert!(state.backup_omitting(&grant.token, &nothing, &ids).is_err());
    assert!(!nothing.exists());
    drop(store);
    drop(state);
    finish(parent);
}

#[test]
fn damaged_state_is_recovered_from_the_second_copy_without_losing_evidence() {
    let flip = |value: &serde_json::Value| {
        let engine = base64::engine::general_purpose::STANDARD;
        let mut bytes = engine.decode(value.as_str().unwrap()).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        serde_json::json!(engine.encode(bytes))
    };
    for damage in ["garbage", "truncated", "absent", "catalog", "wrapped"] {
        let (parent, state, _) = fixture();
        let grant = state.setup(PIN, PIN).unwrap();
        let source = photo(&parent);
        let original = fs::read(&source).unwrap();
        let id = state.import(&grant.token, &source).unwrap()[0].id.clone();
        let path = state.root.join("state.opv");
        let good = fs::read(&path).unwrap();
        assert_eq!(fs::read(state.root.join("state-copy.opv")).unwrap(), good);
        state.lock();
        assert!(!state.status().unwrap().damaged);
        assert!(state.recover_at(PIN, current_epoch(&state)).is_err());
        assert_eq!(fs::read(&path).unwrap(), good);

        let mut json: serde_json::Value = serde_json::from_slice(&good).unwrap();
        let evidence = match damage {
            "garbage" => b"not a vault".to_vec(),
            "truncated" => good[..good.len() / 2].to_vec(),
            "absent" => vec![],
            field => {
                let changed = flip(&json[field]);
                json[field] = changed;
                serde_json::to_vec(&json).unwrap()
            }
        };
        if damage == "absent" {
            fs::remove_file(&path).unwrap();
        } else {
            fs::write(&path, &evidence).unwrap();
        }
        assert!(state.unlock(PIN).is_err(), "{damage}");
        let status = state.status().unwrap();
        assert!(status.damaged && status.recovery_copy, "{damage}");
        assert!(state.setup(PIN, PIN).is_err());

        // Looking, and a wrong PIN, change nothing and still count as attempts.
        let epoch = current_epoch(&state);
        assert!(state.recover_at("654321", epoch).is_err());
        assert_eq!(state.attempts().unwrap().failures, 1);
        let preview = state.inspect_recovery_at(PIN, epoch).unwrap();
        assert_eq!(
            (preview.items, preview.missing, preview.unlisted),
            (1, 0, 0)
        );
        assert_eq!(preview.complete, damage == "wrapped");
        assert_eq!(path.exists(), damage != "absent");
        if damage != "absent" {
            assert_eq!(fs::read(&path).unwrap(), evidence);
        }

        let grant = state.recover_at(PIN, epoch).unwrap();
        let (bytes, ..) = state.media(&grant.token, &id, None).unwrap();
        assert_eq!(&*bytes, &original);
        let kept = damaged_state_files(&state.root);
        if damage == "absent" {
            assert!(kept.is_empty());
        } else {
            assert_eq!(kept, vec![evidence]);
        }
        assert!(!state.status().unwrap().damaged);
        assert!(state.store().unwrap().copy_is_current(1));
        state.lock();
        assert!(state.unlock("654321").is_err());
        assert_eq!(state.unlock(PIN).unwrap().items.len(), 1);
        drop(state);
        finish(parent);
    }
}

#[test]
fn recovery_reports_an_older_copy_and_refuses_unusable_or_newer_state() {
    let (parent, state, _) = fixture();
    let grant = state.setup(PIN, PIN).unwrap();
    let source = photo(&parent);
    state.import(&grant.token, &source).unwrap();
    let path = state.root.join("state.opv");
    let copy = state.root.join("state-copy.opv");
    let older = fs::read(&copy).unwrap();
    let items = state.import(&grant.token, &source).unwrap();
    fs::remove_file(state.root.join(format!("{}.opv", items[0].id))).unwrap();
    let good = fs::read(&path).unwrap();
    fs::write(&copy, &older).unwrap();
    assert!(!state.store().unwrap().copy_is_current(2));
    state.lock();
    // An intact main list always wins and refreshes the copy.
    state.unlock(PIN).unwrap();
    assert_eq!(fs::read(&copy).unwrap(), good);
    fs::write(&copy, &older).unwrap();
    state.lock();

    let mut future: serde_json::Value = serde_json::from_slice(&good).unwrap();
    future["version"] = serde_json::json!(2);
    let future = serde_json::to_vec(&future).unwrap();
    fs::write(&path, &future).unwrap();
    assert!(state.status().is_err());
    assert!(state.recover_at(PIN, current_epoch(&state)).is_err());
    assert_eq!(fs::read(&path).unwrap(), future);

    fs::write(&path, b"damaged").unwrap();
    let preview = state
        .inspect_recovery_at(PIN, current_epoch(&state))
        .unwrap();
    assert_eq!(
        (preview.items, preview.missing, preview.unlisted),
        (1, 1, 1)
    );
    assert!(!preview.complete);

    // A lock between the request and the work prevents any change.
    let stale = current_epoch(&state);
    state.lock();
    assert!(state.recover_at(PIN, stale).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"damaged");

    fs::write(&copy, b"also damaged").unwrap();
    let status = state.status().unwrap();
    assert!(status.damaged && !status.recovery_copy);
    assert!(state.recover_at(PIN, current_epoch(&state)).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"damaged");
    assert_eq!(fs::read(&copy).unwrap(), b"also damaged");
    assert!(damaged_state_files(&state.root).is_empty());
    drop(state);
    finish(parent);
}

#[test]
fn pin_change_rewraps_the_second_copy_so_the_old_pin_opens_neither() {
    let (parent, state, _) = fixture();
    let grant = state.setup(PIN, PIN).unwrap();
    state.import(&grant.token, &photo(&parent)).unwrap();
    state
        .change_pin(&grant.token, PIN, "987654", "987654")
        .unwrap();
    let store = state.store().unwrap();
    assert!(store.copy_is_current(1));
    let (copy, _) = store.state_copy().unwrap();
    assert!(unwrap(&copy, PIN).is_err());
    assert!(unwrap(&copy, "987654").is_ok());
    drop(store);
    drop(state);
    finish(parent);
}

#[test]
fn a_clock_change_never_makes_the_wait_longer_than_the_limit() {
    let (parent, mut state, _) = fixture();
    let clock = Arc::new(AtomicU64::new(1_000_000));
    let source = clock.clone();
    Arc::get_mut(&mut state).unwrap().clock = Box::new(move || source.load(Ordering::SeqCst));
    state.setup(PIN, PIN).unwrap();
    state.lock();
    let normal = Attempts {
        version: 1,
        failures: 12,
        until: 1_000_000 + 128,
    };
    state.write_attempts(&normal).unwrap();
    assert_eq!(state.status().unwrap().retry_after_seconds, 128);
    assert_eq!(state.attempts().unwrap().until, 1_000_128);

    // The clock moves back. The wait restarts at the limit and then counts down.
    clock.store(1000, Ordering::SeqCst);
    let busy = state.operation.lock().unwrap();
    assert_eq!(state.status().unwrap().retry_after_seconds, MAX_WAIT);
    assert_eq!(state.attempts().unwrap().until, 1_000_128);
    drop(busy);
    assert_eq!(state.status().unwrap().retry_after_seconds, MAX_WAIT);
    clock.store(1000 + MAX_WAIT - 1, Ordering::SeqCst);
    assert_eq!(state.status().unwrap().retry_after_seconds, 1);
    assert!(state.unlock(PIN).is_err());
    assert_eq!(state.attempts().unwrap().failures, 12);
    clock.store(1000 + MAX_WAIT, Ordering::SeqCst);
    assert!(state.unlock("654321").is_err());
    let attempts = state.attempts().unwrap();
    assert_eq!(attempts.failures, 13);
    assert_eq!(attempts.until, 1000 + MAX_WAIT + 256);
    assert_eq!(wait_after(u32::MAX), MAX_WAIT);
    clock.store(attempts.until, Ordering::SeqCst);
    state.unlock(PIN).unwrap();
    drop(state);
    finish(parent);
}

#[test]
fn ordinary_paths_are_refused_when_the_vault_location_is_unknown() {
    let root = std::env::temp_dir().join("openphoto-vault-exclusion/private-vault-v1");
    assert!(excluded_from(&root.join("item.opv"), Some(root.clone())));
    assert!(!excluded_from(
        &root.with_file_name("holiday.png"),
        Some(root.clone())
    ));
    assert!(excluded_from(&root.with_file_name("holiday.png"), None));
}
