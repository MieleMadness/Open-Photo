use super::*;
use std::{
    future::Future,
    sync::{atomic::AtomicBool, mpsc},
    task::{Context, Poll, Waker},
};

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
}

#[test]
fn retained_batches_share_one_slot_without_blocking_foreground() {
    let gate = Arc::new(Gate::default());
    let first = gate.retained(|| false).unwrap();
    let batch = gate.clone();
    let (waiting_tx, waiting_rx) = mpsc::channel();
    let (loaded_tx, loaded_rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let _residency = batch
            .retained(|| {
                let _ = waiting_tx.send(());
                false
            })
            .unwrap();
        let _startup = batch.batch_unit(|| false).unwrap();
        loaded_tx.send(()).unwrap();
    });
    waiting_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    assert!(loaded_rx.try_recv().is_err());
    runtime().block_on(async {
        let foreground = tokio::time::timeout(Duration::from_secs(3), gate.foreground(|| false))
            .await
            .expect("Residency waiter must not reserve inference")
            .unwrap();
        assert!(gate.retained.clone().try_lock_owned().is_err());
        assert!(loaded_rx.try_recv().is_err());
        drop(foreground);
    });
    drop(first);
    loaded_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    worker.join().unwrap();
    assert!(gate.retained.clone().try_lock_owned().is_ok());
}

#[test]
fn obsolete_background_residency_waiter_never_starts_loading() {
    let gate = Arc::new(Gate::default());
    let active = gate.retained(|| false).unwrap();
    let batch = gate.clone();
    let (fence, invalidate) = crate::ai_index::test_generation_fence();
    let (waiting_tx, waiting_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let permit = batch.retained(|| {
            let _ = waiting_tx.send(());
            fence.cancelled()
        });
        assert!(permit.is_none());
        done_tx.send(()).unwrap();
    });
    waiting_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    invalidate();
    done_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    worker.join().unwrap();
    assert!(gate.retained.clone().try_lock_owned().is_err());
    drop(active);
    assert!(gate.retained.clone().try_lock_owned().is_ok());
}

#[test]
fn residency_cancellation_at_acquisition_releases_just_acquired_slot() {
    let gate = Gate::default();
    let calls = AtomicUsize::new(0);
    assert!(gate
        .retained(|| calls.fetch_add(1, Ordering::SeqCst) != 0)
        .is_none());
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(gate.retained.clone().try_lock_owned().is_ok());
}

struct PartialModels(Arc<Gate>, Arc<AtomicBool>);
impl Drop for PartialModels {
    fn drop(&mut self) {
        assert!(self.0.retained.clone().try_lock_owned().is_err());
        self.1.store(true, Ordering::SeqCst);
    }
}

#[test]
fn partial_model_failure_and_unwind_drop_models_before_residency() {
    let gate = Arc::new(Gate::default());
    for panic in [false, true] {
        let dropped = Arc::new(AtomicBool::new(false));
        let load = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _residency = gate.retained(|| false).unwrap();
            let _startup = gate.batch_unit(|| false).unwrap();
            let _partial = PartialModels(gate.clone(), dropped.clone());
            if panic {
                panic!("synthetic partial model panic");
            }
            Err::<(), _>("synthetic partial model error")
        }));
        if panic {
            assert!(load.is_err());
        } else {
            assert_eq!(load.unwrap().unwrap_err(), "synthetic partial model error");
        }
        assert!(dropped.load(Ordering::SeqCst));
        assert!(gate.retained.clone().try_lock_owned().is_ok());
        assert!(gate.mutex.clone().try_lock_owned().is_ok());
    }
}

#[test]
fn detached_batch_keeps_residency_until_its_blocking_models_drop() {
    let gate = Arc::new(Gate::default());
    let batch = gate.clone();
    let dropped = Arc::new(AtomicBool::new(false));
    let observed = dropped.clone();
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    runtime().block_on(async {
        let caller = tauri::async_runtime::spawn_blocking(move || {
            let _residency = batch.retained(|| false).unwrap();
            let _models = PartialModels(batch, observed);
            started_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        });
        started_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        drop(caller);
        assert!(!dropped.load(Ordering::SeqCst));
        assert!(gate.retained.clone().try_lock_owned().is_err());
        let foreground = tokio::time::timeout(Duration::from_secs(3), gate.foreground(|| false))
            .await
            .unwrap()
            .unwrap();
        drop(foreground);
        release_tx.send(()).unwrap();
    });
    let _next = gate.retained(|| false).unwrap();
    assert!(dropped.load(Ordering::SeqCst));
}

#[test]
fn dropped_direct_waiter_never_starts_and_releases_registration() {
    let gate = Arc::new(Gate::default());
    let active = gate.mutex.clone().try_lock_owned().unwrap();
    let called = Arc::new(AtomicBool::new(false));
    let observed = called.clone();
    runtime().block_on(async {
        let mut request = Box::pin(gate.run_direct(move || {
            observed.store(true, Ordering::SeqCst);
            Ok(())
        }));
        assert!(request
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
        assert_eq!(gate.waiting.load(Ordering::SeqCst), 1);
        assert!(!called.load(Ordering::SeqCst));
        drop(request);
        assert_eq!(gate.waiting.load(Ordering::SeqCst), 0);
    });
    drop(active);
    assert!(!called.load(Ordering::SeqCst));
}

#[test]
fn dropped_direct_caller_does_not_release_an_active_worker_permit() {
    let gate = Arc::new(Gate::default());
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    runtime().block_on(async {
        let mut request = Box::pin(gate.run_direct(move || {
            started_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            Ok(())
        }));
        assert!(request
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
        started_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        drop(request);
        assert!(gate.mutex.clone().try_lock_owned().is_err());
        release_tx.send(()).unwrap();
        let next = tokio::time::timeout(Duration::from_secs(3), gate.foreground(|| false))
            .await
            .unwrap()
            .unwrap();
        drop(next);
    });
}

#[test]
fn direct_workers_release_admission_on_success_error_and_panic() {
    let gate = Arc::new(Gate::default());
    runtime().block_on(async {
        assert_eq!(gate.run_direct(|| Ok(7)).await.unwrap(), 7);
        assert_eq!(
            gate.run_direct(|| Err::<(), _>("model failure".into()))
                .await
                .unwrap_err(),
            "model failure"
        );
        assert!(gate
            .run_direct(|| -> Result<(), String> { panic!("synthetic worker panic") })
            .await
            .unwrap_err()
            .contains("AI worker failed"));
        assert_eq!(gate.run_direct(|| Ok(8)).await.unwrap(), 8);
    });
}

#[test]
fn direct_commands_share_fifo_admission() {
    let gate = Arc::new(Gate::default());
    let active = gate.mutex.clone().try_lock_owned().unwrap();
    runtime().block_on(async {
        let mut direct = Box::pin(gate.run_direct(|| Ok(42)));
        assert!(direct
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
        let mut next = Box::pin(gate.foreground(|| false));
        assert!(next
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
        assert_eq!(gate.waiting.load(Ordering::SeqCst), 2);
        drop(active);
        assert!(next
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
        assert_eq!(direct.await.unwrap(), 42);
        drop(next.await.unwrap());
        assert_eq!(gate.waiting.load(Ordering::SeqCst), 0);
    });
}

#[test]
fn direct_commands_validate_and_queue_without_premature_work() {
    runtime().block_on(async {
        // The indexing tests can be using the same process-wide gate.
        let _active = tokio::time::timeout(Duration::from_secs(10), global().mutex.lock())
            .await
            .expect("the active indexing step should release the gate");
        let _models = tokio::time::timeout(Duration::from_secs(10), global().search.lock())
            .await
            .expect("the active search should release the gate");
        tokio::time::timeout(Duration::from_secs(2), async {
            assert!(crate::ai_embeddings::ai_index_semantic_batch(
                "unused".into(),
                vec![],
                Some("cuda".into()),
                None
            )
            .await
            .err()
            .unwrap()
            .contains("preference"));
            assert!(crate::ai_ocr::ai_index_ocr_batch(
                "unused".into(),
                vec![],
                Some("cuda".into()),
                None
            )
            .await
            .err()
            .unwrap()
            .contains("preference"));
            assert!(crate::ai_faces::ai_index_faces_batch(
                "unused".into(),
                vec![],
                Some("cuda".into()),
                None,
                None
            )
            .await
            .err()
            .unwrap()
            .contains("preference"));
            assert!(
                crate::ai_text::ai_run_semantic_text(" ".into(), Some("cpu".into()))
                    .await
                    .err()
                    .unwrap()
                    .contains("500 characters")
            );
            assert!(crate::ai_inference::ai_run_semantic_image(
                "unused".into(),
                "unused".into(),
                Some("cuda".into())
            )
            .await
            .err()
            .unwrap()
            .contains("preference"));
            assert!(crate::ai_embeddings::ai_index_semantic_image(
                "unused".into(),
                "unused".into(),
                Some("cuda".into())
            )
            .await
            .err()
            .unwrap()
            .contains("preference"));
            assert!(crate::ai_embeddings::ai_search_semantic_text(
                "unused".into(),
                " ".into(),
                10,
                Some("cpu".into())
            )
            .await
            .err()
            .unwrap()
            .contains("500 characters"));
            assert!(crate::ai_embeddings::ai_search_semantic_text(
                "unused".into(),
                "red square".into(),
                10,
                Some("cuda".into())
            )
            .await
            .err()
            .unwrap()
            .contains("preference"));
            assert!(crate::ai_ocr::ai_ocr_photo(
                "unused".into(),
                "unused".into(),
                Some("cuda".into())
            )
            .await
            .err()
            .unwrap()
            .contains("preference"));
            assert!(crate::ai_faces::ai_detect_faces(
                "unused".into(),
                "unused".into(),
                Some("cuda".into())
            )
            .await
            .err()
            .unwrap()
            .contains("preference"));
        })
        .await
        .unwrap();
        let mut index = Box::pin(crate::ai_embeddings::ai_index_semantic_image(
            "unused".into(),
            "unused".into(),
            Some("cpu".into()),
        ));
        assert!(index
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
        drop(index);
        let mut similar = Box::pin(crate::ai_embeddings::ai_find_similar_by_photo(
            "unused".into(),
            "unused".into(),
            10,
        ));
        assert!(similar
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
        drop(similar);
        let mut search = Box::pin(crate::ai_embeddings::ai_search_semantic_text(
            "unused".into(),
            "red square".into(),
            10,
            Some("cpu".into()),
        ));
        assert!(search
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
        drop(search);
        assert_eq!(global().waiting.load(Ordering::SeqCst), 0);
        assert_eq!(global().searching.load(Ordering::SeqCst), 0);
    });
}

#[test]
fn a_search_runs_beside_recognition_and_holds_back_only_the_next_unit() {
    let gate = Arc::new(Gate::default());
    let unit = gate.background(|| false).unwrap();
    let search = runtime()
        .block_on(async {
            tokio::time::timeout(Duration::from_secs(3), gate.search(|| false)).await
        })
        .expect("a search must not wait for the current photo")
        .unwrap();
    assert!(
        gate.mutex.clone().try_lock_owned().is_err(),
        "still running"
    );
    drop(unit);
    let polls = AtomicUsize::new(0);
    assert!(gate
        .background(|| polls.fetch_add(1, Ordering::SeqCst) >= 2)
        .is_none());
    drop(search);
    assert_eq!(gate.searching.load(Ordering::SeqCst), 0);
    assert!(gate.background(|| false).is_some());
}

#[test]
fn searches_pass_a_direct_command_that_still_waits_for_a_photo() {
    let gate = Arc::new(Gate::default());
    let unit = gate.background(|| false).unwrap();
    let (started_tx, started_rx) = mpsc::channel();
    let (finish_tx, finish_rx) = mpsc::channel();
    runtime().block_on(async {
        let mut direct = Box::pin(gate.run_direct(move || {
            started_tx.send(()).unwrap();
            finish_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            Ok(())
        }));
        let mut poll = Context::from_waker(Waker::noop());
        assert!(direct.as_mut().poll(&mut poll).is_pending());
        // The command has loaded nothing yet, so the search has the models alone.
        let first = tokio::time::timeout(Duration::from_secs(3), gate.search(|| false))
            .await
            .unwrap()
            .unwrap();
        drop(unit);
        tokio::time::sleep(POLL * 2).await;
        assert!(direct.as_mut().poll(&mut poll).is_pending());
        assert!(started_rx.try_recv().is_err(), "two foreground models");
        drop(first);
        assert!(direct.as_mut().poll(&mut poll).is_pending());
        started_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        // Now the command owns the models, and the next search waits or gives up.
        let polls = AtomicUsize::new(0);
        let cancelled = gate.search(|| polls.fetch_add(1, Ordering::SeqCst) >= 2);
        assert!(cancelled.await.is_none());
        assert_eq!(gate.searching.load(Ordering::SeqCst), 0);
        finish_tx.send(()).unwrap();
        direct.await.unwrap();
        assert!(gate.search(|| false).await.is_some());
    });
}

#[test]
fn search_workers_keep_admission_and_release_it_after_errors_and_panics() {
    let gate = Arc::new(Gate::default());
    runtime().block_on(async {
        let error = gate.run_search(|| Err::<(), _>("model failure".into()));
        assert_eq!(error.await.unwrap_err(), "model failure");
        let panic = gate.run_search(|| -> Result<(), String> { panic!("synthetic search panic") });
        assert!(panic.await.unwrap_err().contains("AI worker failed"));
        let (started_tx, started_rx) = mpsc::channel();
        let (finish_tx, finish_rx) = mpsc::channel();
        let mut dropped = Box::pin(gate.run_search(move || {
            started_tx.send(()).unwrap();
            finish_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            Ok(())
        }));
        assert!(dropped
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
        started_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        drop(dropped);
        assert!(gate.search.clone().try_lock_owned().is_err());
        assert_eq!(gate.searching.load(Ordering::SeqCst), 1);
        finish_tx.send(()).unwrap();
        let next = tokio::time::timeout(Duration::from_secs(3), gate.search(|| false));
        drop(next.await.unwrap().unwrap());
        // The worker frees the slot just before it stops counting as a search.
        let end = Instant::now() + Duration::from_secs(3);
        while gate.searching.load(Ordering::SeqCst) != 0 {
            assert!(Instant::now() < end);
            std::thread::sleep(Duration::from_millis(1));
        }
    });
}

#[test]
fn a_running_search_does_not_end_the_decoder_head_start() {
    let gate = Arc::new(Gate::default());
    let _search = runtime().block_on(gate.search(|| false)).unwrap();
    gate.prioritize_playback(Instant::now());
    let polls = AtomicUsize::new(0);
    gate.playback_checkpoint(|| polls.fetch_add(1, Ordering::SeqCst) >= 1);
    assert_eq!(polls.load(Ordering::SeqCst), 2);
}

#[test]
fn saved_results_are_read_or_published_never_both_and_waiting_can_be_cancelled() {
    let gate = Arc::new(Gate::default());
    let reading = gate.saved_results(|| false).unwrap();
    // Pause must not wait for a long search over a large library.
    let (fence, invalidate) = crate::ai_index::test_generation_fence();
    let publisher = gate.clone();
    let (waiting_tx, waiting_rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        publisher
            .saved_results(|| {
                let _ = waiting_tx.send(());
                fence.cancelled()
            })
            .is_none()
    });
    waiting_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    invalidate();
    assert!(worker.join().unwrap());
    drop(reading);
    assert!(gate.saved_results(|| false).is_some());
}

#[test]
fn direct_admission_remains_owned_through_sqlite_publication() {
    let gate = Arc::new(Gate::default());
    let (ready_tx, ready_rx) = mpsc::channel();
    let (commit_tx, commit_rx) = mpsc::channel();
    runtime().block_on(async {
        let mut request = Box::pin(gate.run_direct(move || {
            let mut db = rusqlite::Connection::open_in_memory().map_err(|e| e.to_string())?;
            db.execute_batch("CREATE TABLE result(value INTEGER); INSERT INTO result VALUES(1);")
                .map_err(|e| e.to_string())?;
            let transaction = db.transaction().map_err(|e| e.to_string())?;
            transaction
                .execute("UPDATE result SET value=2", [])
                .map_err(|e| e.to_string())?;
            ready_tx.send(()).unwrap();
            commit_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            transaction.commit().map_err(|e| e.to_string())?;
            db.query_row("SELECT value FROM result", [], |r| r.get::<_, i64>(0))
                .map_err(|e| e.to_string())
        }));
        assert!(request
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
        ready_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert!(gate.mutex.clone().try_lock_owned().is_err());
        commit_tx.send(()).unwrap();
        assert_eq!(request.await.unwrap(), 2);
        assert!(gate.mutex.clone().try_lock_owned().is_ok());
    });
}

#[test]
fn batch_startup_and_image_transactions_yield_to_registered_foreground_work() {
    let gate = Arc::new(Gate::default());
    let batch = gate.clone();
    let (startup_tx, startup_rx) = mpsc::channel();
    let (start_tx, start_rx) = mpsc::channel();
    let (first_tx, first_rx) = mpsc::channel();
    let (finish_tx, finish_rx) = mpsc::channel();
    let (second_tx, second_rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let mut db = rusqlite::Connection::open_in_memory().unwrap();
        {
            let _startup = batch.batch_unit(|| false).unwrap();
            db.execute_batch("CREATE TABLE results(image INTEGER);")
                .unwrap();
            startup_tx.send(()).unwrap();
            start_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        for image in 0..2 {
            let _unit = batch.batch_unit(|| false).unwrap();
            let tx = db.transaction().unwrap();
            tx.execute("INSERT INTO results VALUES(?1)", [image])
                .unwrap();
            if image == 0 {
                first_tx.send(()).unwrap();
                finish_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            } else {
                second_tx.send(()).unwrap();
            }
            tx.commit().unwrap();
        }
        db.query_row("SELECT COUNT(*) FROM results", [], |r| r.get::<_, i64>(0))
            .unwrap()
    });
    startup_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    runtime().block_on(async {
        let mut foreground = Box::pin(gate.foreground(|| false));
        assert!(foreground
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
        start_tx.send(()).unwrap();
        let foreground = tokio::time::timeout(Duration::from_secs(3), foreground)
            .await
            .unwrap()
            .unwrap();
        assert!(first_rx.try_recv().is_err());
        drop(foreground);
        first_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        let mut next = Box::pin(gate.foreground(|| false));
        assert!(next
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
        finish_tx.send(()).unwrap();
        let next = tokio::time::timeout(Duration::from_secs(3), next)
            .await
            .unwrap()
            .unwrap();
        assert!(second_rx.try_recv().is_err());
        drop(next);
        second_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    });
    assert_eq!(worker.join().unwrap(), 2);
}

#[test]
fn detached_batch_worker_retains_its_active_unit_permit() {
    let gate = Arc::new(Gate::default());
    let batch = gate.clone();
    let (started_tx, started_rx) = mpsc::channel();
    let (finish_tx, finish_rx) = mpsc::channel();
    let task = tauri::async_runtime::spawn_blocking(move || {
        let _unit = batch.batch_unit(|| false).unwrap();
        started_tx.send(()).unwrap();
        finish_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    });
    started_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    drop(task);
    assert!(gate.mutex.clone().try_lock_owned().is_err());
    finish_tx.send(()).unwrap();
    runtime().block_on(async {
        let permit = tokio::time::timeout(Duration::from_secs(3), gate.foreground(|| false))
            .await
            .unwrap()
            .unwrap();
        drop(permit);
    });
}

#[test]
fn cancelled_manual_waits_exit_while_the_current_owner_still_holds_admission() {
    let gate = Gate::default();
    for waiting_for_residency in [true, false] {
        let cancel = AtomicBool::new(false);
        let (entered_tx, entered_rx) = mpsc::channel();
        let (finished_tx, finished_rx) = mpsc::channel();
        std::thread::scope(|scope| {
            let _resident = gate.retained.clone().try_lock_owned().unwrap();
            let _inference = gate.mutex.clone().try_lock_owned().unwrap();
            let gate = &gate;
            let cancel = &cancel;
            scope.spawn(move || {
                let waiting = AtomicBool::new(false);
                let cancelled = || {
                    if !waiting.swap(true, Ordering::SeqCst) {
                        entered_tx.send(()).unwrap();
                    }
                    cancel.load(Ordering::SeqCst)
                };
                let permit = if waiting_for_residency {
                    gate.retained(cancelled)
                } else {
                    gate.batch_unit(cancelled)
                };
                finished_tx.send(permit.is_none()).unwrap();
            });
            entered_rx.recv_timeout(Duration::from_secs(3)).unwrap();
            cancel.store(true, Ordering::SeqCst);
            assert!(finished_rx.recv_timeout(Duration::from_secs(3)).unwrap());
        });
    }
}

#[test]
fn cancellation_keeps_committed_results_and_does_not_admit_the_next_image() {
    let gate = Gate::default();
    let cancel = AtomicBool::new(false);
    let cancelled = || cancel.load(Ordering::SeqCst);
    let mut db = rusqlite::Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE results(image INTEGER);")
        .unwrap();

    let _resident = gate.retained(cancelled).unwrap();
    let first = gate.batch_unit(cancelled).unwrap();
    let transaction = db.transaction().unwrap();
    transaction
        .execute("INSERT INTO results VALUES(1)", [])
        .unwrap();
    transaction.commit().unwrap();
    drop(first);

    let second = gate.batch_unit(cancelled).unwrap();
    let transaction = db.transaction().unwrap();
    transaction
        .execute("INSERT INTO results VALUES(2)", [])
        .unwrap();
    cancel.store(true, Ordering::SeqCst);
    assert!(gate.mutex.clone().try_lock_owned().is_err());
    transaction.commit().unwrap();
    drop(second);
    assert!(gate.batch_unit(cancelled).is_none());
    assert!(gate.retained.clone().try_lock_owned().is_err());
    let count = db.query_row("SELECT COUNT(*) FROM results", [], |row| {
        row.get::<_, usize>(0)
    });
    assert_eq!(count.unwrap(), 2);
}

#[test]
#[ignore = "existing pinned bundle; generated image/text only"]
fn direct_command_cpu_acceptance() {
    crate::ai_models::configure_bundled_directory(
        std::env::var_os("OPENPHOTO_AI_BUNDLE_DIRECTORY")
            .expect("staged bundle")
            .into(),
    );
    let directory = std::env::temp_dir().join(format!(
        "openphoto-direct-ai-{}",
        crate::video_project::id()
    ));
    std::fs::create_dir(&directory).unwrap();
    let source = directory.join("synthetic.png");
    image::RgbImage::from_pixel(64, 64, image::Rgb([255, 0, 0]))
        .save(&source)
        .unwrap();
    let before = std::fs::read(&source).unwrap();
    let root = directory.to_string_lossy().into_owned();
    let path = source.to_string_lossy().into_owned();
    runtime().block_on(async {
        let image = crate::ai_inference::ai_run_semantic_image(
            root.clone(),
            path.clone(),
            Some("cpu".into()),
        )
        .await
        .unwrap();
        let text = crate::ai_text::ai_run_semantic_text(
            "a completely red square".into(),
            Some("cpu".into()),
        )
        .await
        .unwrap();
        assert_eq!(image.values.len(), 512);
        assert_eq!(text.values.len(), 512);
        assert_eq!(image.model_key, text.model_key);
        assert_eq!(image.output_shape, [1, 512]);
        let ocr = crate::ai_ocr::ai_ocr_photo(root.clone(), path.clone(), Some("cpu".into()))
            .await
            .unwrap();
        let ocr = serde_json::to_value(ocr).unwrap();
        assert!(ocr["text"].is_string() && ocr["regions"].is_array());
        let faces = crate::ai_faces::ai_detect_faces(root, path, Some("cpu".into()))
            .await
            .unwrap();
        assert!(serde_json::to_value(faces).unwrap().is_array());
    });
    assert_eq!(std::fs::read(&source).unwrap(), before);
    std::fs::remove_file(source).unwrap();
    std::fs::remove_dir(directory).unwrap();
}

#[test]
fn background_already_waiting_yields_the_next_unit_to_foreground() {
    let gate = Arc::new(Gate::default());
    let active = gate.mutex.clone().try_lock_owned().unwrap();
    let (ready_tx, ready_rx) = mpsc::channel();
    let (admitted_tx, admitted_rx) = mpsc::channel();
    let background = gate.clone();
    let worker = std::thread::spawn(move || {
        let polls = AtomicUsize::new(0);
        let permit = background
            .background(|| {
                if polls.fetch_add(1, Ordering::SeqCst) == 1 {
                    ready_tx.send(()).unwrap();
                }
                false
            })
            .unwrap();
        admitted_tx.send(()).unwrap();
        drop(permit);
    });
    ready_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    runtime().block_on(async {
        let mut search = Box::pin(gate.foreground(|| false));
        assert!(matches!(
            search
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop())),
            Poll::Pending
        ));
        assert_eq!(gate.waiting.load(Ordering::SeqCst), 1);
        drop(active);
        let search = search.await.unwrap();
        assert!(matches!(
            admitted_rx.try_recv(),
            Err(mpsc::TryRecvError::Empty)
        ));
        assert_eq!(gate.waiting.load(Ordering::SeqCst), 0);
        drop(search);
    });
    admitted_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    worker.join().unwrap();
}

#[test]
fn foreground_cancellation_leaves_the_active_owner_untouched() {
    let gate = Arc::new(Gate::default());
    let active = gate.mutex.clone().try_lock_owned().unwrap();
    let cancelled = AtomicBool::new(false);
    runtime().block_on(async {
        let mut search = Box::pin(gate.foreground(|| cancelled.load(Ordering::SeqCst)));
        assert!(matches!(
            search
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop())),
            Poll::Pending
        ));
        cancelled.store(true, Ordering::SeqCst);
        assert!(search.await.is_none());
        assert_eq!(gate.waiting.load(Ordering::SeqCst), 0);
        assert!(gate.mutex.clone().try_lock_owned().is_err());
    });
    drop(active);
    assert!(gate.background(|| false).is_some());
}

#[test]
fn dropping_waiting_future_releases_priority_and_its_mutex_queue_position() {
    let gate = Arc::new(Gate::default());
    let active = gate.mutex.clone().try_lock_owned().unwrap();
    runtime().block_on(async {
        let mut search = Box::pin(gate.foreground(|| false));
        assert!(matches!(
            search
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop())),
            Poll::Pending
        ));
        drop(search);
        assert_eq!(gate.waiting.load(Ordering::SeqCst), 0);
        assert!(gate.mutex.clone().try_lock_owned().is_err());
    });
    drop(active);
    assert!(gate.background(|| false).is_some());
}

#[test]
fn background_cancels_while_active_inference_still_owns_the_slot() {
    let gate = Arc::new(Gate::default());
    let active = gate.mutex.clone().try_lock_owned().unwrap();
    let cancelled = Arc::new(AtomicBool::new(false));
    let (ready_tx, ready_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    let background = gate.clone();
    let flag = cancelled.clone();
    let worker = std::thread::spawn(move || {
        let polls = AtomicUsize::new(0);
        let result = background.background(|| {
            if polls.fetch_add(1, Ordering::SeqCst) == 0 {
                ready_tx.send(()).unwrap();
            }
            flag.load(Ordering::SeqCst)
        });
        done_tx.send(result.is_none()).unwrap();
    });
    ready_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    cancelled.store(true, Ordering::SeqCst);
    assert!(done_rx.recv_timeout(Duration::from_secs(2)).unwrap());
    assert!(gate.mutex.clone().try_lock_owned().is_err());
    drop(active);
    worker.join().unwrap();
}

#[test]
fn cancellation_after_mutex_becomes_available_does_not_admit_stale_work() {
    runtime().block_on(async {
        let gate = Arc::new(Gate::default());
        let active = gate.mutex.clone().try_lock_owned().unwrap();
        let cancelled = AtomicBool::new(false);
        let mut search = Box::pin(gate.foreground(|| cancelled.load(Ordering::SeqCst)));
        assert!(matches!(
            search
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop())),
            Poll::Pending
        ));
        drop(active);
        cancelled.store(true, Ordering::SeqCst);
        assert!(search.await.is_none());
        assert_eq!(gate.waiting.load(Ordering::SeqCst), 0);
        assert!(gate.mutex.clone().try_lock_owned().is_ok());
    });
}

#[test]
fn polling_timeouts_preserve_foreground_fifo_even_when_repolled_in_reverse_order() {
    runtime().block_on(async {
        let gate = Arc::new(Gate::default());
        let active = gate.mutex.clone().try_lock_owned().unwrap();
        let mut first = Box::pin(gate.foreground(|| false));
        let mut second = Box::pin(gate.foreground(|| false));
        let mut context = Context::from_waker(Waker::noop());
        assert!(first.as_mut().poll(&mut context).is_pending());
        assert!(second.as_mut().poll(&mut context).is_pending());
        tokio::time::sleep(POLL * 2).await;
        assert!(second.as_mut().poll(&mut context).is_pending());
        assert!(first.as_mut().poll(&mut context).is_pending());
        drop(active);
        let Poll::Ready(Some(first_permit)) = first.as_mut().poll(&mut context) else {
            panic!("First search lost its mutex queue position across a timeout");
        };
        assert!(second.as_mut().poll(&mut context).is_pending());
        drop(first_permit);
        assert!(second.await.is_some());
        assert_eq!(gate.waiting.load(Ordering::SeqCst), 0);
    });
}

#[test]
fn scoped_search_registers_global_priority_before_waiting_for_its_window() {
    runtime().block_on(async {
        let gate = Arc::new(Gate::default());
        let scope = Arc::new(Mutex::new(()));
        let active = gate.search.clone().try_lock_owned().unwrap();
        let window = scope.clone().try_lock_owned().unwrap();
        let cancelled = AtomicBool::new(false);
        let mut search =
            Box::pin(gate.admitted(scope.clone(), || cancelled.load(Ordering::SeqCst)));
        assert!(search
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
        assert_eq!(gate.searching.load(Ordering::SeqCst), 1);
        drop(active);
        assert!(search
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
        assert!(gate.search.clone().try_lock_owned().is_err());
        let polls = AtomicUsize::new(0);
        assert!(gate
            .background(|| polls.fetch_add(1, Ordering::SeqCst) >= 2)
            .is_none());
        cancelled.store(true, Ordering::SeqCst);
        assert!(search.await.is_none());
        assert_eq!(gate.searching.load(Ordering::SeqCst), 0);
        assert!(gate.search.clone().try_lock_owned().is_ok());
        assert!(gate.background(|| false).is_some());
        assert!(scope.clone().try_lock_owned().is_err());
        drop(window);
    });
}

#[test]
fn nested_media_work_defers_new_background_units_without_blocking_search() {
    let gate = Arc::new(Gate::default());
    let active = gate.background(|| false).unwrap();
    let photo = gate.prioritize_media();
    let video = gate.prioritize_media();
    drop(active);
    let search = runtime().block_on(gate.search(|| false)).unwrap();
    drop(search);
    let polls = AtomicUsize::new(0);
    assert!(gate
        .background(|| polls.fetch_add(1, Ordering::SeqCst) > 1)
        .is_none());
    drop(photo);
    polls.store(0, Ordering::SeqCst);
    assert!(gate
        .batch_unit(|| polls.fetch_add(1, Ordering::SeqCst) > 1)
        .is_none());
    drop(video);
    assert!(gate.background(|| false).is_some());
}

#[test]
fn media_starting_during_background_admission_wins_the_recheck() {
    let gate = Arc::new(Gate::default());
    let polls = AtomicUsize::new(0);
    let media = std::cell::OnceCell::new();
    let permit = gate.background(|| {
        let poll = polls.fetch_add(1, Ordering::SeqCst);
        if poll == 1 {
            media.get_or_init(|| gate.prioritize_media());
        }
        poll >= 2
    });
    assert!(permit.is_none());
    assert!(gate.mutex.try_lock().is_ok());
}

#[test]
fn playback_grace_expires_and_overlaps_renders_without_blocking_search() {
    let gate = Arc::new(Gate::default());
    let start = std::time::Instant::now();
    gate.prioritize_playback(start);
    assert!(!gate.can_start_background());
    let search = runtime().block_on(gate.search(|| false)).unwrap();
    drop(search);
    let seek = start + Duration::from_millis(500);
    gate.prioritize_playback(seek);
    gate.prioritize_playback(start);
    assert!(gate.media_active_at(start + PLAYBACK_GRACE));
    assert!(!gate.media_active_at(seek + PLAYBACK_GRACE));
    let render = gate.prioritize_media();
    assert!(gate.media_active_at(seek + PLAYBACK_GRACE));
    drop(render);
    assert!(!gate.media_active_at(seek + PLAYBACK_GRACE));
}

#[test]
fn in_flight_checkpoint_honors_playback_but_yields_to_cancellation_and_search() {
    let gate = Gate::default();
    gate.playback_checkpoint(|| panic!("idle checkpoint polled cancellation"));
    gate.prioritize_playback(Instant::now());
    let calls = AtomicUsize::new(0);
    gate.playback_checkpoint(|| {
        // A newer signal can be received without waiting for this check.
        gate.prioritize_playback(Instant::now());
        calls.fetch_add(1, Ordering::SeqCst) == 1
    });
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    gate.waiting.store(1, Ordering::SeqCst);
    gate.playback_checkpoint(|| panic!("held inference ahead of a search"));
    gate.waiting.store(0, Ordering::SeqCst);
    let until = Instant::now() + Duration::from_millis(15);
    *gate.playback_until.lock().unwrap() = Some(until);
    gate.playback_checkpoint(|| false);
    assert!(Instant::now() >= until);
}

#[test]
fn preparing_a_model_sees_only_other_searches_as_waiting() {
    runtime().block_on(async {
        let gate = Arc::new(Gate::default());
        let _preparing = gate.search(|| false).await.unwrap();
        assert!(!gate.search_waiting(), "its own admission does not count");
        let cancel = AtomicBool::new(false);
        let mut waiting = Box::pin(gate.search(|| cancel.load(Ordering::SeqCst)));
        let mut context = Context::from_waker(Waker::noop());
        assert!(waiting.as_mut().poll(&mut context).is_pending());
        assert!(gate.search_waiting());
        cancel.store(true, Ordering::SeqCst);
        assert!(waiting.await.is_none());
        assert!(!gate.search_waiting());
    });
}
