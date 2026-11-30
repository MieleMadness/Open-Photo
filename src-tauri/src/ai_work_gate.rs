//! Admission for workspace search, one-shot commands and background AI units.
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, OnceLock,
    },
    time::Duration,
};
use tokio::sync::{Mutex, OwnedMutexGuard};

const POLL: Duration = Duration::from_millis(25);

#[derive(Default)]
struct Gate {
    mutex: Arc<Mutex<()>>,
    retained: Arc<Mutex<()>>,
    waiting: AtomicUsize,
}
struct Waiting(Arc<Gate>);
impl Drop for Waiting {
    fn drop(&mut self) {
        self.0.waiting.fetch_sub(1, Ordering::SeqCst);
    }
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
    /// Acquire before inference admission, and retain until every owned model drops.
    /// Foreground work never waits on this slot: one retained group may coexist
    /// with the single foreground group protected by `mutex`.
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

    fn batch_unit(&self) -> Result<OwnedMutexGuard<()>, String> {
        // Like background units, batches never queue ahead of registered foreground work.
        self.background(|| false)
            .ok_or_else(|| "AI batch admission cancelled".into())
    }
    async fn run_direct<T: Send + 'static>(
        self: &Arc<Self>,
        work: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let permit = self
            .foreground(|| false)
            .await
            .ok_or("AI admission cancelled")?;
        tauri::async_runtime::spawn_blocking(move || {
            // The worker, not the caller's future, owns admission through completion.
            let _permit = permit;
            work()
        })
        .await
        .map_err(|e| format!("AI worker failed: {e}"))?
    }
    async fn admitted(
        self: &Arc<Self>,
        scope: Arc<Mutex<()>>,
        cancelled: impl Fn() -> bool,
    ) -> Option<(OwnedMutexGuard<()>, OwnedMutexGuard<()>)> {
        // Register globally before the per-window gate, so an older window request's
        // final scope handoff cannot let another background unit pass a waiting search.
        let inference = self.foreground(&cancelled).await?;
        let scope = lock_cancelled(scope, cancelled).await?;
        Some((scope, inference))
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
            if self.waiting.load(Ordering::SeqCst) == 0 {
                if let Ok(permit) = self.mutex.clone().try_lock_owned() {
                    if cancelled() {
                        return None;
                    }
                    // A search may have registered between the first check and acquisition.
                    if self.waiting.load(Ordering::SeqCst) == 0 {
                        return Some(permit);
                    }
                }
            }
            // Never reserve a FIFO mutex position ahead of a later registered search.
            std::thread::sleep(POLL);
        }
    }
}
pub(crate) async fn foreground(
    scope: Arc<Mutex<()>>,
    cancelled: impl Fn() -> bool,
) -> Option<(OwnedMutexGuard<()>, OwnedMutexGuard<()>)> {
    global().admitted(scope, cancelled).await
}
pub(crate) fn background(cancelled: impl Fn() -> bool) -> Option<OwnedMutexGuard<()>> {
    global().background(cancelled)
}
/// Blocking-worker only. Declare before model owners; never call while holding
/// an inference permit or database transaction. Drop models before this guard.
pub(crate) fn retained(cancelled: impl Fn() -> bool) -> Option<OwnedMutexGuard<()>> {
    global().retained(cancelled)
}
/// Blocking-worker only. Keep the guard through a complete startup/image transaction unit.
pub(crate) fn batch_unit() -> Result<OwnedMutexGuard<()>, String> {
    global().batch_unit()
}
pub(crate) async fn direct<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    global().run_direct(work).await
}

#[cfg(test)]
#[path = "ai_work_gate_tests.rs"]
mod tests;
