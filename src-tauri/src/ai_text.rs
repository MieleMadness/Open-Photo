//! Offline native EmbeddingGemma 2 text queries in the active image/video space.
#[cfg(test)]
#[path = "ai_text_checkpoint_tests.rs"]
mod checkpoint_tests;
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{Condvar, Mutex},
    time::{Duration, Instant},
};

/// Long enough to refine a search, short enough not to keep memory for nothing.
const QUERY_MODEL_IDLE: Duration = Duration::from_secs(120);
/// The query model of the last search. It belongs to the one foreground model
/// group: only work that holds foreground admission takes it, and other
/// foreground models release it first.
static QUERY_MODEL: Slot<(PathBuf, crate::ai_gemma::GemmaSession)> = Slot::new(QUERY_MODEL_IDLE);

/// Holds one value until it is taken, released or unused for `idle`.
struct Slot<T> {
    state: Mutex<SlotState<T>>,
    changed: Condvar,
    idle: Duration,
}
struct SlotState<T> {
    value: Option<(T, Instant)>,
    watched: bool,
}
impl<T: Send + 'static> Slot<T> {
    const fn new(idle: Duration) -> Self {
        Self {
            state: Mutex::new(SlotState {
                value: None,
                watched: false,
            }),
            changed: Condvar::new(),
            idle,
        }
    }
    fn state(&self) -> std::sync::MutexGuard<'_, SlotState<T>> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn take(&self) -> Option<T> {
        // The caller drops the value, never while the lock is held.
        let taken = self.state().value.take();
        self.changed.notify_all();
        taken.map(|(value, _)| value)
    }
    fn keep(&'static self, value: T) {
        let mut state = self.state();
        let previous = state.value.replace((value, Instant::now()));
        if !state.watched {
            // Without a watcher nothing would ever release the value.
            state.watched = std::thread::Builder::new()
                .name("query-model-idle".into())
                .spawn(|| self.watch())
                .is_ok();
            if !state.watched {
                let unwatched = state.value.take();
                drop(state);
                drop(unwatched);
                return;
            }
        }
        drop(state);
        drop(previous);
    }
    fn watch(&self) {
        let mut state = self.state();
        loop {
            let Some((_, since)) = &state.value else {
                state.watched = false;
                return;
            };
            let left = self.idle.saturating_sub(since.elapsed());
            if left.is_zero() {
                let expired = state.value.take();
                state.watched = false;
                drop(state);
                drop(expired);
                return;
            }
            state = self
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }
}
/// Before another foreground model loads, or before the model files change.
pub(crate) fn release_query_model() {
    drop(QUERY_MODEL.take());
}
/// The kept model if its bundle is unchanged. Otherwise a new one, which reads
/// and verifies every file before it is used.
fn query_session(
    device: Option<&str>,
    check: &mut impl FnMut(miele_photo_ai_native::Checkpoint) -> Result<(), String>,
) -> Result<(PathBuf, crate::ai_gemma::GemmaSession), String> {
    let root = crate::ai_models::gemma_bundle_directory()?;
    if let Some(kept) = QUERY_MODEL.take() {
        if kept.0 == root && kept.1.still_verified() {
            return Ok(kept);
        }
    }
    let session = crate::ai_gemma::GemmaSession::new_query_checked(&root, device, check)?;
    Ok((root, session))
}
fn keep_query_session(kept: (PathBuf, crate::ai_gemma::GemmaSession)) {
    // Files that could not be protected need full verification every time.
    if kept.1.still_verified() {
        QUERY_MODEL.keep(kept);
    }
}
/// Load the query model while the user is still typing. Needs foreground admission.
pub(crate) fn prepare_query_model(device: Option<&str>) -> Result<(), String> {
    let mut loaded = false;
    let mut kept = query_session(device, &mut |_| {
        loaded = true;
        Ok(())
    })?;
    if loaded {
        // The first query reads the weights into memory, which takes about 0.1 s.
        // A search that already waits does that itself, so it goes first.
        kept.1.warm_up(&crate::ai_work_gate::search_waiting)?;
    }
    keep_query_session(kept);
    Ok(())
}
#[derive(Serialize)]
pub struct TextInferenceResult {
    tokens: usize,
    pub(crate) values: Vec<f32>,
    #[serde(skip)]
    pub(crate) model_key: String,
}
pub(crate) fn run_semantic_text(
    query: &str,
    device: Option<&str>,
) -> Result<TextInferenceResult, String> {
    run_semantic_text_checked(query, device, |_| Ok(()))
}
pub(crate) fn run_semantic_text_checked(
    query: &str,
    device: Option<&str>,
    mut check: impl FnMut(miele_photo_ai_native::Checkpoint) -> Result<(), String>,
) -> Result<TextInferenceResult, String> {
    crate::ai_gemma::validate_query(query)?;
    crate::ai_runtime::normalized_device(device)?;
    check(miele_photo_ai_native::Checkpoint::VerifyBundle)?;
    let mut kept = query_session(device, &mut check)?;
    let session = &mut kept.1;
    let tokens = session.query_token_count(query)?;
    let mut cancelled = false;
    let values = session.query_checked(query, |point| {
        check(point).inspect_err(|_| cancelled = true)
    });
    let model_key = session.model_key();
    // A cancelled search leaves the model usable. After any other error, reload.
    if values.is_ok() || cancelled {
        keep_query_session(kept);
    }
    Ok(TextInferenceResult {
        tokens,
        values: values?,
        model_key,
    })
}
#[tauri::command]
pub async fn ai_run_semantic_text(
    query: String,
    device: Option<String>,
) -> Result<TextInferenceResult, String> {
    crate::ai_gemma::validate_query(&query)?;
    crate::ai_runtime::normalized_device(device.as_deref())?;
    crate::ai_work_gate::direct_query(move || run_semantic_text(&query, device.as_deref())).await
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Tracked(std::sync::Arc<std::sync::atomic::AtomicUsize>);
    impl Drop for Tracked {
        fn drop(&mut self) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }
    #[test]
    fn a_kept_model_is_released_after_idle_and_use_restarts_the_time() {
        use std::sync::atomic::Ordering::SeqCst;
        let drops = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let slot: &'static Slot<Tracked> =
            Box::leak(Box::new(Slot::new(Duration::from_millis(400))));
        slot.keep(Tracked(drops.clone()));
        for _ in 0..4 {
            std::thread::sleep(Duration::from_millis(150));
            let used = slot.take().expect("use restarts the idle time");
            slot.keep(used);
        }
        assert_eq!(drops.load(SeqCst), 0);
        let end = Instant::now() + Duration::from_secs(10);
        while drops.load(SeqCst) == 0 && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(drops.load(SeqCst), 1);
        assert!(slot.take().is_none());
        // A new value starts a new watcher, and a replaced value is dropped.
        slot.keep(Tracked(drops.clone()));
        slot.keep(Tracked(drops.clone()));
        assert_eq!(drops.load(SeqCst), 2);
        drop(slot.take());
        assert_eq!(drops.load(SeqCst), 3);
    }
    #[test]
    fn cancelled_query_stops_before_model_lookup_and_preserves_validation() {
        let error = run_semantic_text_checked("red square", Some("cpu"), |_| {
            Err("cancelled before lookup".into())
        })
        .err()
        .unwrap();
        assert_eq!(error, "cancelled before lookup");
        assert!(
            run_semantic_text_checked(" ", Some("cpu"), |_| panic!("invalid input"))
                .err()
                .unwrap()
                .contains("500 characters")
        );
        assert!(
            run_semantic_text_checked("red square", Some("cuda"), |_| panic!("invalid device"))
                .err()
                .unwrap()
                .contains("preference")
        );
    }
    #[test]
    fn invalid_text_requests_fail_before_model_or_app_data_access() {
        for query in [" ".to_owned(), "x".repeat(501)] {
            assert!(run_semantic_text(&query, Some("cpu"))
                .err()
                .unwrap()
                .contains("500 characters"));
        }
        assert!(run_semantic_text("red square", Some("cuda"))
            .err()
            .unwrap()
            .contains("preference"));
    }
    #[test]
    fn internal_admission_key_does_not_change_text_ipc_contract() {
        let result = TextInferenceResult {
            tokens: 3,
            values: vec![1.],
            model_key: "internal-only".into(),
        };
        assert_eq!(
            serde_json::to_value(result).unwrap(),
            serde_json::json!({"tokens":3,"values":[1.]})
        );
    }
}
