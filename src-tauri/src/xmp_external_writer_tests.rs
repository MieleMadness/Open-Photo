#[cfg(all(test, windows))]
mod external_writer_tests {
    use super::step2_apply_tests::Fixture;
    use super::*;
    use std::collections::BTreeMap;
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};

    const STYLES: [&str; 4] = ["in_place", "rename_over", "delete_create", "create_new"];
    const CONTROL: &str = "OPENPHOTO_XMP_WRITER_CONTROL";
    const PATIENCE: Duration = Duration::from_secs(60);

    fn external_bytes(turn: usize) -> Vec<u8> {
        format!("external editor save {turn} ")
            .repeat(40)
            .into_bytes()
    }

    /// Save the way common editors do. Ok means the editor was told its save succeeded.
    fn external_save(style: &str, sidecar: &Path, bytes: &[u8]) -> std::io::Result<()> {
        use std::io::Write;
        let create = |path: &Path| -> std::io::Result<()> {
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)?
                .write_all(bytes)
        };
        match style {
            "in_place" => fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(sidecar)?
                .write_all(bytes),
            "rename_over" => {
                let staged = sidecar.with_extension("external-editor");
                create(&staged)?;
                fs::rename(&staged, sidecar).inspect_err(|_| {
                    let _ = fs::remove_file(&staged);
                })
            }
            "delete_create" => {
                match fs::remove_file(sidecar) {
                    Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                        return Err(error)
                    }
                    _ => {}
                }
                create(sidecar)
            }
            _ => create(sidecar),
        }
    }

    /// A message appears complete or not at all.
    fn send(control: &Path, name: &str, value: &serde_json::Value) {
        let staged = control.join(format!("{name}.part"));
        fs::write(&staged, value.to_string()).unwrap();
        fs::rename(staged, control.join(name)).unwrap();
    }
    fn receive(control: &Path, name: &str, mut alive: impl FnMut()) -> serde_json::Value {
        let deadline = Instant::now() + PATIENCE;
        loop {
            if let Ok(text) = fs::read_to_string(control.join(name)) {
                return serde_json::from_str(&text).unwrap();
            }
            alive();
            assert!(Instant::now() < deadline, "No answer for {name}");
            std::hint::spin_loop();
        }
    }

    /// The other program. It returns at once unless the parent test started it.
    #[test]
    fn external_writer_child() {
        let Some(control) = std::env::var_os(CONTROL).map(PathBuf::from) else {
            return;
        };
        for turn in 0.. {
            let order = receive(&control, &format!("go-{turn}"), || {});
            let Some(sidecar) = order["sidecar"].as_str() else {
                return;
            };
            let start = Instant::now();
            let delay = Duration::from_micros(order["delay"].as_u64().unwrap());
            while start.elapsed() < delay {
                std::hint::spin_loop();
            }
            let saved = external_save(
                order["style"].as_str().unwrap(),
                Path::new(sidecar),
                &external_bytes(turn),
            );
            send(
                &control,
                &format!("done-{turn}"),
                &serde_json::json!({"saved":saved.is_ok(),"error":saved.err().map(|e|e.to_string())}),
            );
        }
    }

    struct Writer {
        child: Child,
        control: PathBuf,
        turn: usize,
    }
    impl Writer {
        fn start(label: &str) -> Self {
            let control = std::env::temp_dir().join(format!(
                "openphoto-xmp-writer-{label}-{}",
                std::process::id()
            ));
            fs::create_dir(&control).unwrap();
            let child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "xmp_transactions::external_writer_tests::external_writer_child",
                ])
                .env(CONTROL, &control)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            Self {
                child,
                control,
                turn: 0,
            }
        }
        fn order(&self, sidecar: &Path, style: &str, delay: Duration) {
            send(
                &self.control,
                &format!("go-{}", self.turn),
                &serde_json::json!({"sidecar":sidecar,"style":style,"delay":delay.as_micros() as u64}),
            );
        }
        /// Whether the other program was told its save succeeded, and what it wrote.
        fn outcome(&mut self) -> (bool, Vec<u8>) {
            let (control, child) = (&self.control, &mut self.child);
            let done = receive(control, &format!("done-{}", self.turn), || {
                assert!(child.try_wait().unwrap().is_none(), "The writer stopped")
            });
            let bytes = external_bytes(self.turn);
            self.turn += 1;
            (done["saved"].as_bool().unwrap(), bytes)
        }
    }
    impl Drop for Writer {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
            let _ = fs::remove_dir_all(&self.control);
        }
    }

    /// Spread the saves over the whole app action, and a little before and after it.
    fn delay(round: usize, rounds: usize, action: Duration) -> Duration {
        action.mul_f64(1.3 * round as f64 / rounds as f64)
    }

    fn apply_beside_another_writer(rounds: usize) {
        let mut action = {
            let mut f = Fixture::new();
            let (row, view) = f.proposal();
            let start = Instant::now();
            f.apply(&row, &view).unwrap();
            start.elapsed()
        };
        let mut writer = Writer::start("apply");
        let mut seen = BTreeMap::<String, usize>::new();
        for round in 0..rounds {
            for style in STYLES {
                let mut f = Fixture::new();
                let original = fs::read(f.sidecar()).unwrap();
                let (row, view) = f.proposal();
                writer.order(&f.sidecar(), style, delay(round, rounds, action));
                let start = Instant::now();
                let applied = f.apply(&row, &view);
                if applied.is_ok() {
                    // Follow the current speed of this PC, so that saves keep landing inside.
                    action = (action * 3 + start.elapsed()) / 4;
                }
                let (saved, external) = writer.outcome();
                let context = format!("{style} {round}: saved={saved} applied={applied:?}");
                let current = fs::read(f.sidecar()).ok();
                if saved {
                    // A save that another program was told succeeded is never lost.
                    assert_eq!(current.as_deref(), Some(&external[..]), "{context}");
                } else if applied.is_ok() {
                    assert_eq!(
                        current.as_deref(),
                        Some(row.candidate.as_bytes()),
                        "{context}"
                    );
                } else {
                    // Neither side won, for example because each blocked the other.
                    assert_eq!(current.as_deref(), Some(&original[..]), "{context}");
                }
                // The version the user reviewed and the proposed one stay recoverable.
                let kept = load_review(&f.db, "w", row.id).unwrap();
                assert_eq!(
                    kept.original.as_deref().map(str::as_bytes),
                    Some(&original[..])
                );
                assert_eq!(kept.candidate, row.candidate, "{context}");
                assert!(kept.integrity_error.is_none(), "{context}");
                assert_eq!(kept.state == "applied", applied.is_ok(), "{context}");
                if let Ok(applied) = &applied {
                    let backup = f.root.join(applied.backup_name.as_ref().unwrap());
                    assert_eq!(fs::read(backup).unwrap(), original, "{context}");
                }
                *seen
                    .entry(format!(
                        "{style}: saved={saved} applied={}",
                        applied.is_ok()
                    ))
                    .or_default() += 1;
            }
        }
        println!("Apply beside another program, {action:?} per change: {seen:#?}");
    }

    fn first_save_beside_another_writer(rounds: usize) {
        let first_save = |f: &mut Fixture| {
            batch(
                &mut f.db,
                "w".into(),
                f.root.to_string_lossy().into(),
                vec![f.source.to_string_lossy().into()],
                vec!["New".into()],
            )
            .unwrap()
        };
        let empty = || {
            let f = Fixture::new();
            fs::remove_file(f.sidecar()).unwrap();
            f
        };
        let (mut action, expected) = {
            let mut f = empty();
            let start = Instant::now();
            assert_eq!(first_save(&mut f).created, 1);
            (start.elapsed(), fs::read(f.sidecar()).unwrap())
        };
        let mut writer = Writer::start("first-save");
        let mut seen = BTreeMap::<String, usize>::new();
        for round in 0..rounds {
            for style in STYLES {
                let mut f = empty();
                writer.order(&f.sidecar(), style, delay(round, rounds, action));
                let start = Instant::now();
                let result = first_save(&mut f);
                let created = result.created == 1;
                if created {
                    action = (action * 3 + start.elapsed()) / 4;
                }
                let (saved, external) = writer.outcome();
                let context = format!(
                    "{style} {round}: saved={saved} created={created} errors={:?}",
                    result.errors
                );
                let current = fs::read(f.sidecar()).ok();
                if saved {
                    assert_eq!(current.as_deref(), Some(&external[..]), "{context}");
                } else if created {
                    assert_eq!(current.as_deref(), Some(&expected[..]), "{context}");
                } else {
                    panic!("Both saves were refused: {context}");
                }
                *seen
                    .entry(format!("{style}: saved={saved} created={created}"))
                    .or_default() += 1;
            }
        }
        println!("First save beside another program, {action:?} per save: {seen:#?}");
    }

    #[test]
    fn a_save_by_another_program_survives_a_simultaneous_apply() {
        apply_beside_another_writer(12);
    }
    #[test]
    fn a_save_by_another_program_survives_a_simultaneous_first_save() {
        first_save_beside_another_writer(12);
    }
    #[test]
    #[ignore = "Longer contention run with a separate writer process; synthetic sidecars only"]
    fn a_save_by_another_program_survives_long_contention() {
        apply_beside_another_writer(400);
        first_save_beside_another_writer(400);
    }
}
