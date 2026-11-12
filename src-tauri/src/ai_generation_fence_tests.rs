use super::*;
use std::sync::mpsc;
use std::time::Duration;

#[test]
fn obsolete_and_busy_generations_do_not_execute_publication() {
    let state = AiIndexState::default();
    let fence = GenerationFence::new(&state, 0);
    let busy = state.0.lock().unwrap();
    assert!(fence
        .commit(|| -> Result<(), String> { panic!("busy publication") })
        .unwrap()
        .is_none());
    drop(busy);
    assert_eq!(fence.commit(|| Ok(42)).unwrap(), Some(42));
    state.0.lock().unwrap().generation += 1;
    assert!(fence.cancelled());
    assert!(fence
        .commit(|| -> Result<(), String> { panic!("stale publication") })
        .unwrap()
        .is_none());
}

#[test]
fn generation_change_cannot_acknowledge_inside_an_admitted_commit() {
    let (fence, invalidate) = test_generation_fence();
    let observed = fence.clone();
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        fence.commit(|| {
            started_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(3)).unwrap();
            Ok(42)
        })
    });
    started_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    let (attempt_tx, attempt_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    let cancellation = std::thread::spawn(move || {
        attempt_tx.send(()).unwrap();
        invalidate();
        done_tx.send(()).unwrap();
    });
    attempt_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    assert!(matches!(done_rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
    release_tx.send(()).unwrap();
    assert_eq!(worker.join().unwrap().unwrap(), Some(42));
    done_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    cancellation.join().unwrap();
    assert!(observed.cancelled());
    assert!(observed.commit(|| Ok(43)).unwrap().is_none());
}

#[test]
fn failed_publication_releases_control_and_poisoned_control_fails_closed() {
    let state = AiIndexState::default();
    let fence = GenerationFence::new(&state, 0);
    assert_eq!(
        fence
            .commit(|| Err::<(), _>("commit failed".into()))
            .unwrap_err(),
        "commit failed"
    );
    assert!(state.0.try_lock().is_ok());
    let copy = state.clone();
    assert!(std::thread::spawn(move || {
        let _guard = copy.0.lock().unwrap();
        panic!("synthetic control poison");
    })
    .join()
    .is_err());
    assert!(fence.cancelled());
    assert!(fence
        .commit(|| -> Result<(), String> { panic!("poisoned publication") })
        .is_err());
}
