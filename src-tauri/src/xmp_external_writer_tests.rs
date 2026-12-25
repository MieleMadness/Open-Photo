#[cfg(all(test, windows))]
mod external_writer_tests {
    use super::step2_apply_tests::Fixture;
    use super::*;
    use std::collections::BTreeMap;
    use std::io::BufRead;
    use std::process::{Child, ChildStdin, Command, Stdio};
    use std::sync::mpsc::{channel, Receiver};
    use std::time::{Duration, Instant};

    const STYLES: [&str; 4] = ["in_place", "rename_over", "delete_create", "create_new"];
    /// Holds only the process ID of the test that started the writer.
    const PARENT: &str = "OPENPHOTO_XMP_WRITER_PARENT";
    const START: &str = "start";
    const REPLY: &str = "writer reply: ";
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

    /// What the parent asks for over the pipe. It names a fixture by number and never by path.
    #[derive(Serialize, Deserialize, Clone)]
    #[serde(deny_unknown_fields)]
    struct Order {
        fixture: u64,
        /// The identity of the exact folder that the parent generated.
        folder: String,
        style: String,
        delay: u64,
        turn: usize,
    }
    #[derive(Serialize, Deserialize, Debug)]
    enum Reply {
        Ready,
        Refused(String),
        Done { saved: bool, error: Option<String> },
    }

    /// The only folders the writer can reach: those that `Fixture::new` generates for one process.
    fn fixture_folder(process: u32, number: u64) -> PathBuf {
        std::env::temp_dir().join(format!("openphoto-step2-apply-{process}-{number}"))
    }
    fn fixture_number(process: u32, root: &Path) -> Option<u64> {
        let number = root.file_name()?.to_str()?.rsplit('-').next()?;
        let number = number.parse().ok()?;
        (fixture_folder(process, number).as_os_str() == root.as_os_str()).then_some(number)
    }

    /// Open a real folder, or a real file with one name. Links are never followed.
    fn open_plain(path: &Path, directory: bool) -> Result<fs::File, String> {
        use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
        use windows_sys::Win32::Storage::FileSystem::*;
        let file = fs::OpenOptions::new()
            .read(true)
            // While the folder is open, it cannot be renamed, deleted or swapped.
            .share_mode(
                FILE_SHARE_READ | FILE_SHARE_WRITE | if directory { 0 } else { FILE_SHARE_DELETE },
            )
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)
            .map_err(|error| format!("Cannot open the fixture: {error}"))?;
        let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
        // SAFETY: owned live handle, API initializes info on success.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) } == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        // SAFETY: checked successful initialization above.
        let info = unsafe { info.assume_init() };
        if info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err("The fixture contains a link".into());
        }
        if (info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0) != directory {
            return Err("The fixture has an unexpected layout".into());
        }
        if !directory && info.nNumberOfLinks != 1 {
            return Err("A fixture file has a second name".into());
        }
        Ok(file)
    }

    /// A checked fixture. Its folder stays in place until this is dropped.
    struct Target {
        sidecar: PathBuf,
        folder: fs::File,
    }
    impl Target {
        fn open(process: u32, number: u64) -> Result<Self, String> {
            let root = fixture_folder(process, number);
            let folder = open_plain(&root, true)?;
            let mut media = Vec::new();
            open_plain(&root.join("photo.jpg"), false)?
                .take(64)
                .read_to_end(&mut media)
                .map_err(|error| error.to_string())?;
            if media != b"original-media" {
                return Err("The photo was not generated by a test".into());
            }
            let sidecar = root.join("photo.jpg.xmp");
            match fs::symlink_metadata(&sidecar) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.to_string()),
                Ok(_) => drop(open_plain(&sidecar, false)?),
            }
            Ok(Self { sidecar, folder })
        }
    }

    fn accept(process: u32, line: &str) -> Result<(Order, Target), String> {
        let order: Order =
            serde_json::from_str(line).map_err(|error| format!("Not an order: {error}"))?;
        if !STYLES.contains(&order.style.as_str()) {
            return Err("Unknown way to save".into());
        }
        let target = Target::open(process, order.fixture)?;
        if identity(&target.folder)? != order.folder {
            return Err("This is not the folder that the parent generated".into());
        }
        Ok((order, target))
    }

    /// The other program. It returns at once unless the parent test started it, and it
    /// stops when the parent closes the pipe. Nothing is written before an order is accepted.
    #[test]
    fn external_writer_child() {
        let Some(parent) = std::env::var_os(PARENT) else {
            return;
        };
        let parent: u32 = parent.to_str().unwrap().parse().unwrap();
        // The test harness prints to the same pipe, so each reply gets its own marked line.
        let reply = |reply: Reply| {
            let mut out = std::io::stdout().lock();
            writeln!(out, "\n{REPLY}{}", serde_json::to_string(&reply).unwrap()).unwrap();
            out.flush().unwrap();
        };
        let mut lines = std::io::stdin().lines();
        while let Some(line) = lines.next() {
            let (order, target) = match accept(parent, &line.unwrap()) {
                Ok(accepted) => accepted,
                Err(reason) => {
                    reply(Reply::Refused(reason));
                    continue;
                }
            };
            reply(Reply::Ready);
            if !matches!(lines.next(), Some(Ok(line)) if line == START) {
                return;
            }
            let start = Instant::now();
            let delay = Duration::from_micros(order.delay);
            while start.elapsed() < delay {
                std::hint::spin_loop();
            }
            let saved = external_save(&order.style, &target.sidecar, &external_bytes(order.turn));
            drop(target);
            reply(Reply::Done {
                saved: saved.is_ok(),
                error: saved.err().map(|error| error.to_string()),
            });
        }
    }

    struct Writer {
        child: Child,
        orders: ChildStdin,
        replies: Receiver<Reply>,
        turn: usize,
    }
    impl Writer {
        fn launch() -> Self {
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "xmp_transactions::external_writer_tests::external_writer_child",
                ])
                .env(PARENT, std::process::id().to_string())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            let orders = child.stdin.take().unwrap();
            let output = std::io::BufReader::new(child.stdout.take().unwrap());
            let (sender, replies) = channel();
            // Ends with the writer, because that closes the pipe.
            std::thread::spawn(move || {
                for line in output.lines().map_while(Result::ok) {
                    if let Some(reply) = line.strip_prefix(REPLY) {
                        if sender.send(serde_json::from_str(reply).unwrap()).is_err() {
                            return;
                        }
                    }
                }
            });
            Self {
                child,
                orders,
                replies,
                turn: 0,
            }
        }
        fn send(&mut self, line: &str) {
            writeln!(self.orders, "{line}").expect("The writer stopped");
        }
        fn reply(&self) -> Reply {
            self.replies
                .recv_timeout(PATIENCE)
                .expect("The writer stopped or did not answer")
        }
        fn order(&self, f: &Fixture, style: &str, delay: Duration) -> Result<Order, String> {
            let process = std::process::id();
            let fixture = fixture_number(process, &f.root).ok_or("Not a generated fixture")?;
            let target = Target::open(process, fixture)?;
            assert_eq!(target.sidecar, f.sidecar());
            Ok(Order {
                fixture,
                folder: identity(&target.folder)?,
                style: style.into(),
                delay: delay.as_micros() as u64,
                turn: self.turn,
            })
        }
        /// Both sides check the fixture here, before the race, so that the checks cannot delay it.
        fn prepare(&mut self, f: &Fixture, style: &str, delay: Duration) -> Race<'_> {
            let order = self.order(f, style, delay).unwrap();
            self.send(&serde_json::to_string(&order).unwrap());
            let race = Race {
                writer: self,
                finished: false,
            };
            let reply = race.writer.reply();
            assert!(matches!(reply, Reply::Ready), "{reply:?}");
            race
        }
        fn stop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
    impl Drop for Writer {
        fn drop(&mut self) {
            self.stop();
        }
    }

    /// One accepted order. If the test fails halfway, the writer stops before the fixture is removed.
    struct Race<'a> {
        writer: &'a mut Writer,
        finished: bool,
    }
    impl Race<'_> {
        fn start(&mut self) {
            self.writer.send(START);
        }
        /// Whether the other program was told its save succeeded, and what it wrote.
        fn outcome(mut self) -> (bool, Vec<u8>) {
            let reply = self.writer.reply();
            let Reply::Done { saved, error } = reply else {
                panic!("Unexpected answer: {reply:?}");
            };
            assert_eq!(saved, error.is_none());
            self.finished = true;
            let bytes = external_bytes(self.writer.turn);
            self.writer.turn += 1;
            (saved, bytes)
        }
    }
    impl Drop for Race<'_> {
        fn drop(&mut self) {
            if !self.finished {
                self.writer.stop();
            }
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
        let mut writer = Writer::launch();
        let mut seen = BTreeMap::<String, usize>::new();
        for round in 0..rounds {
            for style in STYLES {
                let mut f = Fixture::new();
                let original = fs::read(f.sidecar()).unwrap();
                let (row, view) = f.proposal();
                let mut race = writer.prepare(&f, style, delay(round, rounds, action));
                let start = Instant::now();
                race.start();
                let applied = f.apply(&row, &view);
                if applied.is_ok() {
                    // Follow the current speed of this PC, so that saves keep landing inside.
                    action = (action * 3 + start.elapsed()) / 4;
                }
                let (saved, external) = race.outcome();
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
        let mut writer = Writer::launch();
        let mut seen = BTreeMap::<String, usize>::new();
        for round in 0..rounds {
            for style in STYLES {
                let mut f = empty();
                let mut race = writer.prepare(&f, style, delay(round, rounds, action));
                let start = Instant::now();
                race.start();
                let result = first_save(&mut f);
                let created = result.created == 1;
                if created {
                    action = (action * 3 + start.elapsed()) / 4;
                }
                let (saved, external) = race.outcome();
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

    /// The photo and every file beside it, except the database that the fixture keeps open.
    fn photo_files(root: &Path) -> BTreeMap<String, Vec<u8>> {
        fs::read_dir(root)
            .unwrap()
            .map(|entry| entry.unwrap())
            .map(|entry| (entry.file_name().into_string().unwrap(), entry.path()))
            .filter(|(name, _)| !name.starts_with("user-data.sqlite"))
            .map(|(name, path)| (name, fs::read(path).unwrap()))
            .collect()
    }

    #[test]
    fn the_parent_names_only_folders_that_it_generated() {
        let f = Fixture::new();
        let process = std::process::id();
        let number = fixture_number(process, &f.root).unwrap();
        assert_eq!(fixture_folder(process, number), f.root);
        let name = f.root.file_name().unwrap().to_str().unwrap();
        let temp = std::env::temp_dir();
        for other in [
            temp.clone(),
            temp.join(format!("other-{number}")),
            temp.join("nested").join(name),
            temp.join("..").join(name),
            f.root.join("..").join(name),
            f.root.join("photo.jpg"),
            fixture_folder(process.wrapping_add(1), number),
            temp.join(format!("openphoto-step2-apply-{process}-+{number}")),
            PathBuf::from(name),
        ] {
            assert_eq!(fixture_number(process, &other), None, "{other:?}");
        }
    }

    #[test]
    fn the_other_program_refuses_everything_but_the_generated_fixture() {
        let [f, other, linked, alias] = std::array::from_fn(|_| Fixture::new());
        fs::remove_file(linked.sidecar()).unwrap();
        fs::hard_link(alias.sidecar(), linked.sidecar()).unwrap();
        // Right name and layout, but the photo does not come from the fixture.
        let process = std::process::id();
        let foreign = fixture_folder(process, u64::MAX);
        fs::create_dir(&foreign).unwrap();
        fs::write(foreign.join("photo.jpg"), b"another-photo").unwrap();
        fs::write(foreign.join("photo.jpg.xmp"), b"another-sidecar").unwrap();
        // Right name, but it leads to another folder.
        let junction = fixture_folder(process, u64::MAX - 1);
        let output = Command::new("cmd.exe")
            .args(["/c", "mklink", "/J"])
            .arg(&junction)
            .arg(&other.root)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");

        let folders = [&f.root, &other.root, &linked.root, &alias.root, &foreign];
        let before = folders.map(|root| photo_files(root));
        let mut writer = Writer::launch();
        assert!(writer.order(&linked, "in_place", Duration::ZERO).is_err());
        let id = |root: &Path| identity(&open_plain(root, true).unwrap()).unwrap();
        for style in STYLES {
            let good = writer.order(&f, style, Duration::ZERO).unwrap();
            let line = |fixture: u64, folder: String| {
                serde_json::to_string(&Order {
                    fixture,
                    folder,
                    ..good.clone()
                })
                .unwrap()
            };
            let number = |f: &Fixture| fixture_number(process, &f.root).unwrap();
            let mut with_path = serde_json::to_value(&good).unwrap();
            with_path["sidecar"] = serde_json::json!(other.sidecar());
            let mut path_as_number = serde_json::to_value(&good).unwrap();
            path_as_number["fixture"] = serde_json::json!(other.root);
            for (order, reason) in [
                (with_path.to_string(), "Not an order: unknown field"),
                (path_as_number.to_string(), "Not an order: invalid type"),
                ("not JSON".into(), "Not an order"),
                (line(number(&other), id(&f.root)), "This is not the folder"),
                (line(number(&f), id(&other.root)), "This is not the folder"),
                (line(u64::MAX - 2, id(&f.root)), "Cannot open the fixture"),
                (line(u64::MAX, id(&foreign)), "The photo was not generated"),
                (
                    line(u64::MAX - 1, id(&other.root)),
                    "The fixture contains a link",
                ),
                (
                    line(number(&linked), id(&linked.root)),
                    "A fixture file has a second name",
                ),
            ] {
                writer.send(&order);
                let reply = writer.reply();
                assert!(
                    matches!(&reply, Reply::Refused(why) if why.starts_with(reason)),
                    "{style}: expected {reason}, got {reply:?}"
                );
                assert_eq!(folders.map(|root| photo_files(root)), before, "{reason}");
            }
        }
        let mut unknown = writer.order(&f, "in_place", Duration::ZERO).unwrap();
        unknown.style = "remove_everything".into();
        writer.send(&serde_json::to_string(&unknown).unwrap());
        let reply = writer.reply();
        assert!(matches!(&reply, Reply::Refused(why) if why == "Unknown way to save"));
        assert_eq!(folders.map(|root| photo_files(root)), before);

        // The same writer was able to save all along, and it reaches only the named fixture.
        for style in &STYLES[..3] {
            let mut race = writer.prepare(&f, style, Duration::ZERO);
            race.start();
            let (saved, bytes) = race.outcome();
            assert!(saved, "{style}");
            assert_eq!(fs::read(f.sidecar()).unwrap(), bytes, "{style}");
            assert_eq!(photo_files(&f.root).len(), 2, "{style}");
        }
        assert_eq!(folders.map(|root| photo_files(root))[1..], before[1..]);

        drop(writer);
        // Removes the link itself and then only files created above.
        fs::remove_dir(&junction).unwrap();
        fs::remove_file(foreign.join("photo.jpg")).unwrap();
        fs::remove_file(foreign.join("photo.jpg.xmp")).unwrap();
        fs::remove_dir(&foreign).unwrap();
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
