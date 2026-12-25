//! Admission for workspace search, one-shot commands and background AI units.
//!
//! Three locks, always taken in this order: `mutex`, `search`, `results`.
//! - `mutex`: recognition. One background unit or one direct command at a time.
//! - `search`: the one foreground model group. A typed search or a direct command.
//! - `results`: a search reads saved results, or recognition commits new ones.
//!
//! A typed search does not take `mutex`. It runs beside the photo that is being
//! recognized, so it neither waits for that photo nor makes it start again.
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, OnceLock,
    },
    time::{Duration, Instant},
};
use tokio::sync::{Mutex, OwnedMutexGuard};

const PLAYBACK_GRACE: Duration = Duration::from_millis(1500);
const POLL: Duration = Duration::from_millis(25);
/// Reading or committing saved results is short, so look again soon.
const RESULTS_POLL: Duration = Duration::from_millis(5);

#[derive(Default)]
struct Gate {
    mutex: Arc<Mutex<()>>,
    search: Arc<Mutex<()>>,
    results: Arc<Mutex<()>>,
    retained: Arc<Mutex<()>>,
    /// Direct commands that wait for recognition to finish its unit.
    waiting: AtomicUsize,
    /// Typed searches, from their request until they end.
    searching: AtomicUsize,
    media: AtomicUsize,
    playback_until: std::sync::Mutex<Option<Instant>>,
}
/// A media operation never waits for the AI mutex. Background work checks
/// this signal between items. Explicit foreground searches remain eligible.
#[must_use]
pub(crate) struct MediaPriority(Arc<Gate>);
impl Drop for MediaPriority {
    fn drop(&mut self) {
        self.0.media.fetch_sub(1, Ordering::SeqCst);
    }
}
pub(crate) fn media_priority() -> MediaPriority {
    global().prioritize_media()
}
pub(crate) fn media_active() -> bool {
    global().media_active_at(Instant::now())
}

/// A short, self-expiring head start for the decoder. A closed window or
/// abandoned seek must never strand background indexing behind an open lease.
#[tauri::command]
pub fn video_playback_priority() {
    global().prioritize_playback(Instant::now());
}
/// Only at background inference boundaries, never inside a transaction.
/// A foreground search must not wait for the decoder's grace period.
pub(crate) fn playback_checkpoint(cancelled: impl Fn() -> bool) {
    global().playback_checkpoint(cancelled);
}

struct Waiting(Arc<Gate>);
impl Drop for Waiting {
    fn drop(&mut self) {
        self.0.waiting.fetch_sub(1, Ordering::SeqCst);
    }
}
struct Searching(Arc<Gate>);
impl Drop for Searching {
    fn drop(&mut self) {
        self.0.searching.fetch_sub(1, Ordering::SeqCst);
    }
}
/// Held through a whole typed search. No new background unit starts meanwhile,
/// and no other foreground model loads.
#[must_use]
pub(crate) struct SearchPermit {
    _slot: OwnedMutexGuard<()>,
    _searching: Searching,
}
fn global() -> &'static Arc<Gate> {
    static GATE: OnceLock<Arc<Gate>> = OnceLock::new();
    GATE.get_or_init(|| Arc::new(Gate::default()))
}

/// Keep a single queued lock future across polling timeouts, preserving its FIFO position.
async fn lock_cancelled(
    mutex: Arc<Mutex<()>>,
    cancelled: impl Fn() -> bool,
) -> Option<OwnedMutexGuard<()>> {
    if cancelled() {
        return None;
    }
    let mut lock = Box::pin(mutex.lock_owned());
    loop {
        if cancelled() {
            return None;
        }
        if let Ok(permit) = tokio::time::timeout(POLL, lock.as_mut()).await {
            return if cancelled() { None } else { Some(permit) };
        }
    }
}
impl Gate {
    fn prioritize_media(self: &Arc<Self>) -> MediaPriority {
        self.media.fetch_add(1, Ordering::SeqCst);
        MediaPriority(self.clone())
    }
    fn prioritize_playback(&self, now: Instant) {
        if let Ok(mut until) = self.playback_until.lock() {
            let next = now + PLAYBACK_GRACE;
            *until = Some(until.map_or(next, |current| current.max(next)));
        }
    }
    fn media_active_at(&self, now: Instant) -> bool {
        self.media.load(Ordering::SeqCst) != 0
            || self
                .playback_until
                .lock()
                .is_ok_and(|until| until.is_some_and(|deadline| now < deadline))
    }
    fn playback_checkpoint(&self, cancelled: impl Fn() -> bool) {
        // Snapshot the deadline. Repeated seeks cannot extend this wait, and
        // the deadline mutex is always released before checking cancellation.
        let Some(until) = self.playback_until.lock().ok().and_then(|guard| *guard) else {
            return;
        };
        while let Some(remaining) = until.checked_duration_since(Instant::now()) {
            if self.waiting.load(Ordering::SeqCst) != 0 || cancelled() {
                break;
            }
            std::thread::sleep(POLL.min(remaining));
        }
    }
    fn can_start_background(&self) -> bool {
        self.waiting.load(Ordering::SeqCst) == 0
            && self.searching.load(Ordering::SeqCst) == 0
            && !self.media_active_at(Instant::now())
    }
    /// Acquire before inference admission, and retain until every owned model drops.
    /// Foreground work never waits on this slot: one retained group may coexist
    /// with the single foreground group protected by `search`.
    fn retained(&self, cancelled: impl Fn() -> bool) -> Option<OwnedMutexGuard<()>> {
        loop {
            if cancelled() {
                return None;
            }
            if let Ok(permit) = self.retained.clone().try_lock_owned() {
                return if cancelled() { None } else { Some(permit) };
            }
            std::thread::sleep(POLL);
        }
    }

    fn batch_unit(&self, cancelled: impl Fn() -> bool) -> Option<OwnedMutexGuard<()>> {
        // Like background units, batches never queue ahead of registered foreground work.
        self.background(cancelled)
    }
    async fn run_direct<T: Send + 'static>(
        self: &Arc<Self>,
        work: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let permit = self
            .foreground(|| false)
            .await
            .ok_or("AI admission cancelled")?;
        // Only now, so that searches continue while this command waits for a photo.
        let models = self.search.clone().lock_owned().await;
        run_admitted((models, permit), work).await
    }
    async fn run_search<T: Send + 'static>(
        self: &Arc<Self>,
        work: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let permit = self
            .search(|| false)
            .await
            .ok_or("AI admission cancelled")?;
        run_admitted(permit, work).await
    }
    async fn admitted(
        self: &Arc<Self>,
        scope: Arc<Mutex<()>>,
        cancelled: impl Fn() -> bool,
    ) -> Option<(OwnedMutexGuard<()>, SearchPermit)> {
        // Register globally before the per-window gate, so an older window request's
        // final scope handoff cannot let another background unit pass a waiting search.
        let search = self.search(&cancelled).await?;
        let scope = lock_cancelled(scope, cancelled).await?;
        Some((scope, search))
    }
    async fn search(self: &Arc<Self>, cancelled: impl Fn() -> bool) -> Option<SearchPermit> {
        if cancelled() {
            return None;
        }
        self.searching.fetch_add(1, Ordering::SeqCst);
        let searching = Searching(self.clone());
        let slot = lock_cancelled(self.search.clone(), cancelled).await?;
        Some(SearchPermit {
            _slot: slot,
            _searching: searching,
        })
    }
    fn search_waiting(&self) -> bool {
        self.searching.load(Ordering::SeqCst) > 1
    }
    fn saved_results(&self, cancelled: impl Fn() -> bool) -> Option<OwnedMutexGuard<()>> {
        loop {
            if cancelled() {
                return None;
            }
            if let Ok(guard) = self.results.clone().try_lock_owned() {
                return Some(guard);
            }
            std::thread::sleep(RESULTS_POLL);
        }
    }
    async fn foreground(
        self: &Arc<Self>,
        cancelled: impl Fn() -> bool,
    ) -> Option<OwnedMutexGuard<()>> {
        if cancelled() {
            return None;
        }
        self.waiting.fetch_add(1, Ordering::SeqCst);
        let _waiting = Waiting(self.clone());
        lock_cancelled(self.mutex.clone(), cancelled).await
    }
    fn background(&self, cancelled: impl Fn() -> bool) -> Option<OwnedMutexGuard<()>> {
        loop {
            if cancelled() {
                return None;
            }
            if self.can_start_background() {
                if let Ok(permit) = self.mutex.clone().try_lock_owned() {
                    if cancelled() {
                        return None;
                    }
                    // A search may have registered between the first check and acquisition.
                    if self.can_start_background() {
                        return Some(permit);
                    }
                }
            }
            // Never reserve a FIFO mutex position ahead of a later registered search.
            std::thread::sleep(POLL);
        }
    }
}
async fn run_admitted<P: Send + 'static, T: Send + 'static>(
    permit: P,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        // The worker, not the caller's future, owns admission through completion.
        let _permit = permit;
        work()
    })
    .await
    .map_err(|e| format!("AI worker failed: {e}"))?
}
/// A workspace search: the window's own gate, then the foreground model group.
pub(crate) async fn foreground(
    scope: Arc<Mutex<()>>,
    cancelled: impl Fn() -> bool,
) -> Option<(OwnedMutexGuard<()>, SearchPermit)> {
    global().admitted(scope, cancelled).await
}
/// Blocking-worker only. A search holds this while it reads saved results, and
/// recognition while it commits new ones, so neither waits inside SQLite. Prepare
/// and verify a result first: a staged SQLite transaction does not stop readers.
/// Take it before any indexing control lock, never during inference or while a
/// source file is read, and never twice.
pub(crate) fn saved_results(cancelled: impl Fn() -> bool) -> Option<OwnedMutexGuard<()>> {
    global().saved_results(cancelled)
}
/// A blocking worker can already be processing a large photo when playback
/// starts. Let the decoder preempt that CPU work between admission checks.
#[must_use]
pub(crate) struct BackgroundPermit {
    #[cfg(windows)]
    _priority: scheduling::BackgroundPriority,
    _slot: OwnedMutexGuard<()>,
}
pub(crate) fn background(cancelled: impl Fn() -> bool) -> Option<BackgroundPermit> {
    let slot = global().background(cancelled)?;
    Some(BackgroundPermit {
        #[cfg(windows)]
        _priority: scheduling::BackgroundPriority::enter(),
        _slot: slot,
    })
}

#[cfg(windows)]
mod scheduling {
    use std::{marker::PhantomData, rc::Rc};
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, GetThreadPriority, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
        THREAD_PRIORITY_NORMAL,
    };

    // Worker threads can be reused. Never carry this guard across threads.
    pub(super) struct BackgroundPriority {
        changed: bool,
        _same_thread: PhantomData<Rc<()>>,
    }

    fn priority() -> i32 {
        // SAFETY: the pseudo-handle always refers to the calling thread.
        unsafe { GetThreadPriority(GetCurrentThread()) }
    }
    fn set_priority(value: i32) -> bool {
        // SAFETY: only this thread is changed, using a standard priority level.
        unsafe { SetThreadPriority(GetCurrentThread(), value) != 0 }
    }
    impl BackgroundPriority {
        pub(super) fn enter() -> Self {
            // Respect non-default priorities and leave admission unaffected
            // when Windows cannot report or adjust the scheduling level.
            let changed =
                priority() == THREAD_PRIORITY_NORMAL && set_priority(THREAD_PRIORITY_BELOW_NORMAL);
            Self {
                changed,
                _same_thread: PhantomData,
            }
        }
    }
    impl Drop for BackgroundPriority {
        fn drop(&mut self) {
            if self.changed && priority() == THREAD_PRIORITY_BELOW_NORMAL {
                set_priority(THREAD_PRIORITY_NORMAL);
            }
        }
    }

    #[test]
    fn background_priority_is_thread_local_and_restores_after_nested_work() {
        let before = priority();
        std::thread::spawn(|| {
            assert_eq!(priority(), THREAD_PRIORITY_NORMAL);
            let outer = BackgroundPriority::enter();
            assert_eq!(priority(), THREAD_PRIORITY_BELOW_NORMAL);
            drop(BackgroundPriority::enter());
            assert_eq!(priority(), THREAD_PRIORITY_BELOW_NORMAL);
            drop(outer);
            assert_eq!(priority(), THREAD_PRIORITY_NORMAL);
        })
        .join()
        .unwrap();
        assert_eq!(priority(), before);
    }
}
/// Blocking-worker only. Declare before model owners; never call while holding
/// an inference permit or database transaction. Drop models before this guard.
pub(crate) fn retained(cancelled: impl Fn() -> bool) -> Option<OwnedMutexGuard<()>> {
    global().retained(cancelled)
}
/// Blocking-worker only. Keep the guard through a complete startup/image transaction unit.
pub(crate) fn batch_unit(cancelled: impl Fn() -> bool) -> Option<OwnedMutexGuard<()>> {
    global().batch_unit(cancelled)
}
pub(crate) async fn direct<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    global()
        .run_direct(move || {
            // The kept query model counts as the one foreground model group.
            crate::ai_text::release_query_model();
            work()
        })
        .await
}
/// Another typed search waits. Only for work that is admitted as one itself.
pub(crate) fn search_waiting() -> bool {
    global().search_waiting()
}
/// Like `direct`, for work that uses no other model than the query model.
pub(crate) async fn direct_query<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    global().run_search(work).await
}

#[cfg(test)]
#[path = "ai_work_gate_tests.rs"]
mod tests;
