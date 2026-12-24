//! The real worker loop over small generated files, a disposable database and a
//! stand-in for the models. Every restart opens the same database again.
use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::JoinHandle;

type Recognize = Arc<dyn Fn(&Job, &GenerationFence) -> Result<bool, String> + Send + Sync>;

struct Library {
    folder: std::path::PathBuf,
    media: Arc<Mutex<Vec<Media>>>,
    state: AiIndexState,
    /// Every item handed to a model, in order.
    handled: Arc<Mutex<Vec<(String, String)>>>,
    loads: Arc<AtomicUsize>,
    active: Arc<AtomicUsize>,
    overlapped: Arc<AtomicBool>,
    workers: Mutex<Vec<JoinHandle<()>>>,
}
impl Drop for Library {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
fn open(folder: &std::path::Path) -> Result<Connection, String> {
    let db = Connection::open(folder.join("ai-work.sqlite")).map_err(|e| e.to_string())?;
    db.busy_timeout(Duration::from_secs(5)).unwrap();
    initialize(&db)?;
    Ok(db)
}
#[test]
fn queue_cleanup_rejects_reused_rowids_after_another_writer_commits() {
    let library = Library::new(1);
    let mut db = open(&library.folder).unwrap();
    let writer = open(&library.folder).unwrap();
    let media = library.media.lock().unwrap();
    reconcile(&mut db, "a", &media, &[]).unwrap();
    let version = data_version(&db).unwrap();
    writer
        .execute_batch(
            "BEGIN IMMEDIATE;
             CREATE TEMP TABLE saved AS SELECT rowid AS id,* FROM jobs;
             DELETE FROM jobs;
             UPDATE saved SET path='replacement.jpg';
             INSERT INTO jobs(rowid,workspace,root,path,modified,bytes,service,model,status,source_version)
             SELECT id,workspace,root,path,modified,bytes,service,model,status,source_version FROM saved;
             COMMIT;",
        )
        .unwrap();
    assert!(!write_queue(&mut db, &|| true, Some(version), |_| {
        panic!("stale rowids reached cleanup")
    })
    .unwrap());
    reconcile(&mut db, "a", &[], &[]).unwrap();
    let remaining: i64 = db
        .query_row("SELECT count(*) FROM jobs", [], |r| r.get(0))
        .unwrap();
    assert_eq!(remaining, 0);
}

fn entry(root: &std::path::Path, path: &std::path::Path) -> Media {
    let (root, path) = (root.to_str().unwrap(), path.to_str().unwrap());
    let meta = std::fs::metadata(path).unwrap();
    let modified = meta.modified().unwrap().duration_since(UNIX_EPOCH).unwrap();
    (
        root.into(),
        path.into(),
        modified.as_secs() as i64,
        meta.len(),
        crate::source_version::capture(root, path).unwrap(),
    )
}
impl Library {
    fn new(photos: usize) -> Self {
        let folder =
            std::env::temp_dir().join(format!("openphoto-worker-{}", crate::video_project::id()));
        std::fs::create_dir_all(folder.join("photos")).unwrap();
        let library = Self {
            folder,
            media: Default::default(),
            state: configured("a"),
            handled: Default::default(),
            loads: Default::default(),
            active: Default::default(),
            overlapped: Default::default(),
            workers: Default::default(),
        };
        for i in 0..photos {
            library.write(&format!("{i}.jpg"), &format!("generated photo {i}"));
        }
        library.sync();
        library
    }
    fn root(&self) -> std::path::PathBuf {
        self.folder.join("photos")
    }
    fn path(&self, name: &str) -> String {
        self.root().join(name).to_str().unwrap().to_owned()
    }
    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.root().join(name), text).unwrap();
    }
    fn sync(&self) {
        let mut files: Vec<_> = std::fs::read_dir(self.root())
            .unwrap()
            .map(|file| entry(&self.root(), &file.unwrap().path()))
            .collect();
        files.sort_by(|a, b| a.1.cmp(&b.1));
        *self.media.lock().unwrap() = files;
    }
    fn db(&self) -> Connection {
        open(&self.folder).unwrap()
    }
    /// As closing and opening the app: only the database survives.
    fn restart(&mut self) {
        self.finish();
        self.state = configured("a");
    }
    fn configure(&self, workspace: &str) {
        let paused = paused(&self.db(), workspace).unwrap();
        let mut control = self.state.0.lock().unwrap();
        control.config.as_mut().unwrap().workspace = workspace.into();
        control.config.as_mut().unwrap().paused = paused;
        control.generation += 1;
    }
    fn pause(&self, workspace: &str, paused: bool) {
        apply_pause(&self.db(), &self.state, workspace, paused).unwrap();
    }
    fn start(&self, recognize: &Recognize) {
        if !claim(&mut self.state.0.lock().unwrap()) {
            return;
        }
        let state = self.state.clone();
        let folder = self.folder.clone();
        let media = self.media.clone();
        let (recognize, handled) = (recognize.clone(), self.handled.clone());
        let (loads, active) = (self.loads.clone(), self.active.clone());
        let overlapped = self.overlapped.clone();
        let worker = std::thread::spawn(move || {
            run_with(
                state,
                || open(&folder),
                |_| Ok(media.lock().unwrap().clone()),
                |_, _, _| {
                    loads.fetch_add(1, Ordering::SeqCst);
                    let (recognize, handled) = (recognize.clone(), handled.clone());
                    let (active, overlapped) = (active.clone(), overlapped.clone());
                    Ok(Worker::Test(Box::new(move |job, fence| {
                        if active.fetch_add(1, Ordering::SeqCst) != 0 {
                            overlapped.store(true, Ordering::SeqCst);
                        }
                        let item = (job.service.clone(), job.path.clone());
                        handled.lock().unwrap().push(item);
                        let result = recognize(job, fence);
                        active.fetch_sub(1, Ordering::SeqCst);
                        result
                    })))
                },
            );
        });
        self.workers.lock().unwrap().push(worker);
    }
    /// Wait for every worker started so far. False if one panicked.
    fn finish(&self) -> bool {
        let workers = std::mem::take(&mut *self.workers.lock().unwrap());
        let mut fine = true;
        for worker in workers {
            fine &= worker.join().is_ok();
        }
        fine
    }
    fn run(&self, recognize: &Recognize) {
        self.start(recognize);
        assert!(self.finish(), "the worker must survive");
    }
    fn count(&self, workspace: &str, status: &str) -> usize {
        self.db()
            .query_row(
                "SELECT COUNT(*) FROM jobs WHERE workspace=?1 AND status=?2",
                [workspace, status],
                |r| r.get(0),
            )
            .unwrap()
    }
    fn job(&self, workspace: &str, name: &str, service: &str) -> (String, Option<String>) {
        self.db()
            .query_row(
                "SELECT status,error FROM jobs WHERE workspace=?1 AND path=?2 AND service=?3",
                [workspace, &self.path(name), service],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
    }
    fn take_handled(&self) -> Vec<(String, String)> {
        std::mem::take(&mut *self.handled.lock().unwrap())
    }
}
fn configured(workspace: &str) -> AiIndexState {
    AiIndexState(Arc::new(Mutex::new(Control {
        config: Some(Config {
            workspace: workspace.into(),
            enabled: true,
            paused: false,
            device: "cpu".into(),
            engine: None,
        }),
        ..Default::default()
    })))
}
fn succeed() -> Recognize {
    Arc::new(|_, _| Ok(true))
}
/// Blocks the first photo until the test releases it, as a long recognition does.
struct Held {
    recognize: Recognize,
    entered: std::sync::mpsc::Receiver<()>,
    release: std::sync::mpsc::Sender<()>,
}
impl Held {
    fn wait(&self) {
        self.entered.recv_timeout(Duration::from_secs(20)).unwrap();
    }
}
fn held() -> Held {
    let (enter, entered) = std::sync::mpsc::channel();
    let (release, released) = std::sync::mpsc::channel::<()>();
    let gate = Mutex::new(Some((enter, released)));
    Held {
        recognize: Arc::new(move |_, _| {
            let gate = gate.lock().unwrap().take();
            if let Some((enter, released)) = gate {
                enter.send(()).unwrap();
                released.recv_timeout(Duration::from_secs(20)).unwrap();
            }
            Ok(true)
        }),
        entered,
        release,
    }
}

/// Photo search as the real worker does it, with a counted stand-in for the model.
fn storing(folder: &std::path::Path, encodes: Arc<AtomicUsize>) -> Recognize {
    use crate::ai_embeddings::{
        embedding_is_current, initialize, same_photo_vector, store_embedding,
    };
    let folder = folder.to_owned();
    Arc::new(move |job, _| {
        if job.service != "semantic" {
            return Ok(true);
        }
        let db = Connection::open(folder.join("vectors.sqlite")).unwrap();
        initialize(&db)?;
        let (root, path, key) = (&job.root, &job.path, "model");
        let version = crate::source_version::capture(root, path)?;
        if embedding_is_current(&db, root, path, job.modified, key, &version)? {
            return Ok(true);
        }
        let values = same_photo_vector(&db, key, &version)?.unwrap_or_else(|| {
            encodes.fetch_add(1, Ordering::SeqCst);
            vec![0.5; 512]
        });
        store_embedding(&db, root, path, job.modified, key, &values, &version)?;
        Ok(true)
    })
}

#[test]
fn reopening_an_unchanged_library_hands_nothing_to_a_model_and_writes_nothing() {
    let mut library = Library::new(4);
    let encodes = Arc::new(AtomicUsize::new(0));
    let recognize = storing(&library.folder, encodes.clone());
    library.run(&recognize);
    assert_eq!(library.count("a", "indexed"), 12);
    assert_eq!(encodes.load(Ordering::SeqCst), 4);
    for (name, status) in [("0.jpg", "failed"), ("1.jpg", "skipped")] {
        let changed = library
            .db()
            .execute(
                "UPDATE jobs SET status=?1 WHERE path=?2 AND service='ocr'",
                [status, &library.path(name)],
            )
            .unwrap();
        assert_eq!(changed, 1);
    }
    library.take_handled();
    let file = library.folder.join("ai-work.sqlite");
    let saved = std::fs::read(&file).unwrap();
    for _ in 0..3 {
        library.restart();
        library.loads.store(0, Ordering::SeqCst);
        library.run(&recognize);
        assert!(library.take_handled().is_empty());
        assert_eq!(library.loads.load(Ordering::SeqCst), 0, "no model loads");
        assert!(library.state.0.lock().unwrap().error.is_none());
    }
    assert!(
        saved == std::fs::read(&file).unwrap(),
        "an unchanged library leaves the queue file as it was"
    );
    // The app died after saving the vector and before finishing the job.
    library
        .db()
        .execute(
            "UPDATE jobs SET status='running' WHERE path=?1 AND service='semantic'",
            [library.path("2.jpg")],
        )
        .unwrap();
    // A paused library stays untouched until Resume.
    library.pause("a", true);
    library.restart();
    library.configure("a");
    library.run(&recognize);
    assert!(library.take_handled().is_empty());
    library.pause("a", false);
    library.run(&recognize);
    let expected = [("semantic".to_owned(), library.path("2.jpg"))];
    assert_eq!(library.take_handled(), expected);
    assert_eq!(library.job("a", "2.jpg", "semantic").0, "indexed");
    assert_eq!(library.job("a", "0.jpg", "ocr").0, "failed");
    assert_eq!(library.job("a", "1.jpg", "ocr").0, "skipped");
    // Excluded, then included again: the queue returns, the vectors never left.
    for change in [
        "INSERT INTO exclusions VALUES('a',?1)",
        "DELETE FROM exclusions WHERE folder=?1",
    ] {
        let root = library.root().to_str().unwrap().to_owned();
        library.db().execute(change, [root]).unwrap();
        library.restart();
        library.run(&recognize);
    }
    assert_eq!(library.count("a", "indexed"), 12);
    assert_eq!(encodes.load(Ordering::SeqCst), 4, "nothing encoded twice");
}

#[test]
fn a_photo_that_keeps_closing_the_app_is_set_aside() {
    let library = Library::new(2);
    let media = library.media.lock().unwrap().clone();
    reconcile(&mut library.db(), "a", &media, &[]).unwrap();
    let mut tries = 0;
    for _ in 0..10 {
        // What a crash leaves behind: the job that was being worked on.
        let job = next(&library.db(), "a").unwrap().unwrap();
        if job.path != library.path("0.jpg") {
            break;
        }
        tries += 1;
        library
            .db()
            .execute(
                "UPDATE jobs SET status='running' WHERE path=?1 AND service=?2",
                [&job.path, &job.service],
            )
            .unwrap();
        reconcile(&mut library.db(), "a", &media, &[]).unwrap();
    }
    assert_eq!(tries, 3, "then the next photo gets its turn");
    let (status, error) = library.job("a", "0.jpg", "semantic");
    assert_eq!(status, "failed");
    assert!(error.unwrap().contains("closed"));
}

#[test]
fn a_panic_fails_one_photo_and_the_rest_still_run() {
    let library = Library::new(3);
    let bad = library.path("1.jpg");
    let recognize: Recognize = Arc::new(move |job, _| {
        assert!(
            job.path != bad || job.service != "semantic",
            "generated decoder panic"
        );
        Ok(true)
    });
    library.start(&recognize);
    let survived = library.finish();
    let running = library.state.0.lock().unwrap().running;
    assert!(!running, "a dead worker must not look busy forever");
    assert!(survived);
    assert_eq!(library.count("a", "indexed"), 8);
    let (status, error) = library.job("a", "1.jpg", "semantic");
    assert_eq!(status, "failed");
    assert!(error.unwrap().contains("unexpectedly"));
}

#[test]
fn a_folder_that_disappears_during_a_photo_waits_instead_of_failing_it() {
    let library = Library::new(2);
    let hold = held();
    library.start(&hold.recognize);
    hold.wait();
    let away = library.folder.join("unplugged");
    std::fs::rename(library.root(), &away).unwrap();
    hold.release.send(()).unwrap();
    assert!(library.finish());
    assert_eq!(library.count("a", "failed"), 0, "the photo itself is fine");
    assert_eq!(library.count("a", "blocked"), 6);
    std::fs::rename(&away, library.root()).unwrap();
    // "Try again" in the panel.
    library.pause("a", false);
    library.run(&succeed());
    assert_eq!(library.count("a", "indexed"), 6);
}

#[test]
fn pause_resume_pause_during_a_photo_keeps_one_worker_and_drops_the_stale_result() {
    let library = Library::new(3);
    let hold = held();
    library.start(&hold.recognize);
    hold.wait();
    for paused in [true, false, true] {
        library.pause("a", paused);
        library.start(&hold.recognize);
    }
    assert_eq!(library.workers.lock().unwrap().len(), 1, "no second worker");
    assert!(library.state.idle_stamp().is_err());
    hold.release.send(()).unwrap();
    assert!(library.finish());
    assert_eq!(library.count("a", "indexed"), 0);
    assert_eq!(library.count("a", "running"), 0, "nobody is working on it");
    assert_eq!(library.take_handled().len(), 1);
    library.state.idle_stamp().unwrap();
    library.pause("a", false);
    library.run(&hold.recognize);
    assert_eq!(library.count("a", "indexed"), 9);
    assert!(!library.overlapped.load(Ordering::SeqCst));
}

#[test]
fn cancel_then_requeue_during_a_photo_loses_and_repeats_nothing() {
    let library = Library::new(3);
    let hold = held();
    library.start(&hold.recognize);
    hold.wait();
    let media = library.media.lock().unwrap().clone();
    let skipped = skip_remaining(
        &mut library.db(),
        &library.state,
        "a",
        || Ok(media),
        || Ok(vec![]),
    );
    assert_eq!(skipped.unwrap(), 9);
    library.start(&hold.recognize);
    hold.release.send(()).unwrap();
    assert!(library.finish());
    assert_eq!(
        library.count("a", "skipped"),
        9,
        "also the unfinished photo"
    );
    library.take_handled();
    assert_eq!(queue_skipped(&library.db(), "a").unwrap(), 9);
    library.pause("a", false);
    library.run(&hold.recognize);
    assert_eq!(library.count("a", "indexed"), 9);
    let handled = library.take_handled();
    assert_eq!(handled.len(), 9);
    assert_eq!(handled.iter().collect::<HashSet<_>>().len(), 9);
}

#[test]
fn work_added_while_the_worker_finishes_is_never_forgotten() {
    let library = Library::new(1);
    let recognize = succeed();
    for round in 0..60 {
        library.start(&recognize);
        // Land at a different point of the last steps each time.
        std::thread::sleep(Duration::from_millis(round % 20 * 4));
        library.write("0.jpg", &format!("edit {round}"));
        library.sync();
        library.state.0.lock().unwrap().generation += 1;
        library.start(&recognize);
        assert!(library.finish());
        assert_eq!(library.count("a", "indexed"), 3, "round {round}");
    }
    assert!(!library.overlapped.load(Ordering::SeqCst));
}

#[test]
fn a_photo_edited_during_recognition_waits_for_sync_and_then_runs_again() {
    let library = Library::new(1);
    let hold = held();
    library.start(&hold.recognize);
    hold.wait();
    // Same size and time, other content.
    let file = library.root().join("0.jpg");
    let time = file.metadata().unwrap().modified().unwrap();
    library.write("0.jpg", "generated photo X");
    let handle = std::fs::File::options().write(true).open(&file).unwrap();
    handle.set_modified(time).unwrap();
    drop(handle);
    hold.release.send(()).unwrap();
    assert!(library.finish());
    assert_eq!(library.count("a", "indexed"), 0);
    let error = library.job("a", "0.jpg", "semantic").1.unwrap();
    assert!(error.contains("Sync"), "{error}");
    library.sync();
    library.configure("a");
    library.run(&hold.recognize);
    assert_eq!(library.count("a", "indexed"), 3);
}

#[test]
fn switching_workspace_during_a_photo_keeps_both_queues_correct() {
    let library = Library::new(2);
    let media = library.media.lock().unwrap().clone();
    reconcile(&mut library.db(), "b", &media, &[]).unwrap();
    library.pause("b", true);
    let hold = held();
    library.start(&hold.recognize);
    hold.wait();
    library.configure("b");
    library.start(&hold.recognize);
    hold.release.send(()).unwrap();
    assert!(library.finish());
    let indexed = || (library.count("a", "indexed"), library.count("b", "indexed"));
    // B is paused, so nothing ran there. A's photo was given up, not finished.
    assert_eq!(library.take_handled().len(), 1);
    assert_eq!(indexed(), (0, 0));
    library.pause("b", false);
    library.run(&hold.recognize);
    assert_eq!(indexed(), (0, 6));
    library.configure("a");
    library.run(&hold.recognize);
    assert_eq!(indexed(), (6, 6));
}

fn many(count: usize) -> Vec<Media> {
    let item = |i| {
        (
            "C:/many".into(),
            format!("C:/many/{i}.jpg"),
            1,
            2,
            format!("v{i}"),
        )
    };
    (0..count).map(item).collect()
}

#[test]
fn updating_the_queue_waits_for_another_writer() {
    let library = Library::new(1);
    let mut db = library.db();
    let folder = library.folder.clone();
    let (locked, ready) = std::sync::mpsc::channel();
    let writer = std::thread::spawn(move || {
        let db = open(&folder).unwrap();
        db.execute_batch("BEGIN IMMEDIATE; INSERT INTO pauses VALUES('other');")
            .unwrap();
        locked.send(()).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        db.execute_batch("COMMIT").unwrap();
    });
    ready.recv().unwrap();
    let result = reconcile(&mut db, "a", &many(3), &[]);
    writer.join().unwrap();
    result.unwrap();
    assert_eq!(library.count("a", "pending"), 9);
}

#[test]
fn pause_does_not_wait_until_a_large_library_is_queued() {
    let library = Library::new(0);
    let media = many(60_000);
    *library.media.lock().unwrap() = media.clone();
    library.start(&succeed());
    let db = library.db();
    db.busy_timeout(Duration::ZERO).unwrap();
    let started = Instant::now();
    // Until the worker holds the write lock.
    while db.execute_batch("BEGIN IMMEDIATE; ROLLBACK").is_ok() {
        assert!(started.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(3));
    }
    let pressed = Instant::now();
    library.pause("a", true);
    println!(
        "PAUSE while queueing 60,000 photos took {:?}",
        pressed.elapsed()
    );
    assert!(library.finish());
    let queued = library.count("a", "pending");
    assert!(queued < 180_000, "Pause waited for all {queued} steps");
    library.pause("a", false);
    reconcile(&mut library.db(), "a", &media, &[]).unwrap();
    assert_eq!(library.count("a", "pending"), 180_000);
}

#[cfg(windows)]
#[test]
#[ignore = "counts process handles and memory, so it must run alone"]
fn repeated_reopen_resume_and_failure_use_no_more_memory_or_handles() {
    use super::scale_tests::{handles, memory};
    let mut library = Library::new(4);
    let fail: Recognize = Arc::new(|_, _| Err("Generated failure".into()));
    let mut usage = Vec::new();
    let requeue = "UPDATE jobs SET status='pending',error=NULL";
    for cycle in 0..220 {
        library.restart();
        library.run(&fail);
        assert_eq!(library.count("a", "failed"), 12);
        library.db().execute(requeue, []).unwrap();
        library.pause("a", true);
        library.run(&fail);
        library.pause("a", false);
        library.run(&succeed());
        assert_eq!(library.count("a", "indexed"), 12);
        library.db().execute(requeue, []).unwrap();
        library.take_handled();
        if cycle % 100 == 19 {
            usage.push((handles(), memory().0));
        }
    }
    println!("RESOURCES handles and private bytes after 20, 120 and 220 cycles: {usage:?}");
    assert!(usage[2].0 <= usage[0].0 + 4, "{usage:?}");
    assert!(usage[2].1 <= usage[0].1 + (4 << 20), "{usage:?}");
}
