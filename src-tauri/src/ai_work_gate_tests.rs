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
        let active = gate.mutex.clone().try_lock_owned().unwrap();
        let window = scope.clone().try_lock_owned().unwrap();
        let cancelled = AtomicBool::new(false);
        let mut search =
            Box::pin(gate.admitted(scope.clone(), || cancelled.load(Ordering::SeqCst)));
        assert!(search
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
        assert_eq!(gate.waiting.load(Ordering::SeqCst), 1);
        drop(active);
        assert!(search
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
        assert!(gate.mutex.clone().try_lock_owned().is_err());
        cancelled.store(true, Ordering::SeqCst);
        assert!(search.await.is_none());
        assert_eq!(gate.waiting.load(Ordering::SeqCst), 0);
        assert!(gate.mutex.clone().try_lock_owned().is_ok());
        assert!(scope.clone().try_lock_owned().is_err());
        drop(window);
    });
}
