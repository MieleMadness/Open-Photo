//! Local AI execution-provider policy.
//! Automatic mode prefers Windows DirectML and always permits CPU fallback.
use ort::ep::{DirectML, ExecutionProvider};
use ort::session::{builder::SessionBuilder, Session};
use serde::Serialize;
use std::sync::OnceLock;

/// Cooperative OCR/People boundaries; active native/OS calls are not interrupted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WorkCheckpoint {
    ModelVerification,
    Runtime,
    Detector,
    Secondary,
    Ready,
    Decode,
    Detection,
    DetectionRecovery,
    DetectionFinished,
    Item,
    ItemFinished,
    Finished,
}
pub(crate) fn collect_checked<I, T>(
    items: impl IntoIterator<Item = I>,
    mut check: impl FnMut(WorkCheckpoint) -> Result<(), String>,
    mut process: impl FnMut(I) -> Result<Option<T>, String>,
) -> Result<Vec<T>, String> {
    let mut output = Vec::new();
    for item in items {
        check(WorkCheckpoint::Item)?;
        let value = process(item)?;
        check(WorkCheckpoint::ItemFinished)?;
        if let Some(value) = value {
            output.push(value);
        }
    }
    Ok(output)
}

pub(crate) fn environment() -> Result<ort::environment::Environment, String> {
    // ORT rc.15 permits one environment per process, including after a session
    // drops. Keep it alive and share it across images, text, People, and OCR.
    static ENVIRONMENT: OnceLock<Result<ort::environment::Environment, String>> = OnceLock::new();
    ENVIRONMENT
        .get_or_init(|| {
            ort::init()
                .with_name("Open-Photo")
                .with_telemetry(false)
                .build()
                .map_err(|e| e.to_string())
        })
        .clone()
}

#[derive(Serialize)]
pub struct AiRuntimeStatus {
    directml_compiled: bool,
    directml_available: bool,
    automatic_policy: &'static str,
    cpu_fallback: bool,
    /// This build can run photo search recognition on the GPU.
    gpu_recognition: bool,
    /// Why photo search recognition last moved to CPU, if it did.
    gpu_recognition_fallback: Option<String>,
}

pub(crate) fn normalized_device(device: Option<&str>) -> Result<&'static str, String> {
    match device.unwrap_or("auto") {
        "auto" => Ok("auto"),
        "cpu" => Ok("cpu"),
        _ => Err("AI processing preference must be 'auto' or 'cpu'".into()),
    }
}

pub(crate) fn configure_session(
    builder: SessionBuilder,
    device: Option<&str>,
) -> Result<SessionBuilder, String> {
    configure_with_provider(builder, device, DirectML::default())
}

// The paired tests can pass a nonexistent adapter without changing application
// preferences, environment variables, or the device chosen in production.
pub(crate) fn configure_with_provider(
    builder: SessionBuilder,
    device: Option<&str>,
    provider: DirectML,
) -> Result<SessionBuilder, String> {
    let device = normalized_device(device)?;
    // Bound ORT-managed CPU work, including nodes that fall back from DirectML.
    // Provider/library workers are outside this session setting.
    let builder = miele_photo_ai_native::configure_session_pool(builder)?
        .with_intra_threads(1)
        .map_err(|e| e.to_string())?
        .with_inter_threads(1)
        .map_err(|e| e.to_string())?
        .with_parallel_execution(false)
        .map_err(|e| e.to_string())?;
    match device {
        "cpu" => builder
            .with_no_environment_execution_providers()
            .map_err(|e| e.to_string()),
        "auto" => builder
            .with_execution_providers([provider.build().error_on_failure()])
            .map_err(|e| format!("Unable to configure DirectML execution provider: {e}")),
        _ => unreachable!(),
    }
}

// Registration can succeed even if building the graph fails. Drop the failed
// builder before starting one clean CPU session. Never replay inference.
pub(crate) fn with_cpu_fallback<T>(
    device: Option<&str>,
    before_retry: impl FnOnce() -> Result<(), String>,
    mut load: impl FnMut(&str) -> Result<T, String>,
) -> Result<T, String> {
    let mode = normalized_device(device)?;
    match load(mode) {
        Err(first) if mode == "auto" => {
            before_retry()?;
            let session =
                load("cpu").map_err(|second| format!("{first}. CPU retry failed: {second}"))?;
            note_loaded("cpu");
            Ok(session)
        }
        result => {
            if result.is_ok() {
                note_loaded(if mode == "auto" { "gpu" } else { "cpu" });
            }
            result
        }
    }
}

thread_local! {
    static LOADED: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
}
fn note_loaded(device: &'static str) {
    LOADED.with_borrow_mut(|loaded| {
        // Only `devices_used` reads this. Never grow without it.
        if loaded.len() < 8 {
            loaded.push(device);
        }
    });
}
/// The device that the sessions loaded by `work` on this thread ended up on,
/// after any CPU fallback: "gpu", "cpu", or "mixed" when they differ.
pub(crate) fn devices_used<T>(work: impl FnOnce() -> T) -> (T, Option<&'static str>) {
    LOADED.with_borrow_mut(Vec::clear);
    let result = work();
    let device = LOADED.with_borrow_mut(|loaded| {
        let first = loaded.first().copied();
        let mixed = loaded.iter().any(|&device| Some(device) != first);
        loaded.clear();
        if mixed {
            Some("mixed")
        } else {
            first
        }
    });
    (result, device)
}

pub(crate) fn load_session(
    environment: &ort::environment::Environment,
    device: Option<&str>,
    path: &std::path::Path,
    label: &str,
    before_retry: impl FnOnce() -> Result<(), String>,
) -> Result<Session, String> {
    with_cpu_fallback(device, before_retry, |mode| {
        let builder = Session::builder(environment).map_err(|e| e.to_string())?;
        configure_session(builder, Some(mode))?
            .commit_from_file(path)
            .map_err(|e| format!("Cannot load {label}: {e}"))
    })
}

pub(crate) fn directml_available() -> bool {
    DirectML::is_available().unwrap_or(false)
}

#[tauri::command]
pub fn ai_runtime_status() -> AiRuntimeStatus {
    let directml_available = directml_available();
    AiRuntimeStatus {
        directml_compiled: true,
        directml_available,
        automatic_policy: "DirectML first, CPU fallback",
        cpu_fallback: true,
        gpu_recognition: crate::ai_gemma::gpu::COMPILED,
        gpu_recognition_fallback: crate::ai_gemma::gpu::fallback(),
    }
}

#[cfg(test)]
mod tests {
    use super::{devices_used, normalized_device, with_cpu_fallback};

    #[test]
    fn reports_the_device_after_fallback() {
        let load = |gpu_works: bool| {
            with_cpu_fallback(
                Some("auto"),
                || Ok(()),
                |mode| {
                    if mode == "cpu" || gpu_works {
                        Ok(())
                    } else {
                        Err("no adapter".into())
                    }
                },
            )
        };
        assert_eq!(devices_used(|| load(true)).1, Some("gpu"));
        assert_eq!(devices_used(|| load(false)).1, Some("cpu"));
        assert_eq!(devices_used(|| (load(true), load(false))).1, Some("mixed"));
        assert_eq!(devices_used(|| ()).1, None);
    }

    #[test]
    fn automatic_retries_session_initialization_once_on_cpu() {
        let mut attempts = Vec::new();
        let mut checked = false;
        let result = with_cpu_fallback(
            None,
            || {
                checked = true;
                Ok(())
            },
            |mode| {
                attempts.push(mode.to_owned());
                if mode == "auto" {
                    Err("graph initialization failed".into())
                } else {
                    Ok(42)
                }
            },
        );
        assert_eq!(result, Ok(42));
        assert!(checked);
        assert_eq!(attempts, ["auto", "cpu"]);
    }

    #[test]
    fn cancelled_session_load_never_retries() {
        let result = with_cpu_fallback::<()>(
            Some("auto"),
            || Err("cancelled".into()),
            |mode| {
                assert_eq!(mode, "auto");
                Err("registration failed".into())
            },
        );
        assert_eq!(result.unwrap_err(), "cancelled");
    }

    #[test]
    fn cpu_and_successful_automatic_sessions_never_retry() {
        let result = with_cpu_fallback(
            Some("auto"),
            || panic!("retry"),
            |mode| {
                assert_eq!(mode, "auto");
                Ok(17)
            },
        );
        assert_eq!(result, Ok(17));
        let error = with_cpu_fallback::<()>(
            Some("cpu"),
            || panic!("retry"),
            |mode| {
                assert_eq!(mode, "cpu");
                Err("bad model".into())
            },
        );
        assert_eq!(error.unwrap_err(), "bad model");
        assert!(with_cpu_fallback::<()>(Some("cuda"), || panic!(), |_| panic!()).is_err());
    }

    #[test]
    fn failed_retry_reports_both_session_errors() {
        let mut attempts = 0;
        let error = with_cpu_fallback::<()>(
            Some("auto"),
            || Ok(()),
            |mode| {
                attempts += 1;
                Err(format!("{mode} load error"))
            },
        )
        .unwrap_err();
        assert_eq!(attempts, 2);
        assert!(error.contains("auto load error") && error.contains("cpu load error"));
    }

    #[test]
    fn configured_cpu_builder_uses_the_retained_runtime() {
        let environment = super::environment().unwrap();
        let builder = ort::session::Session::builder(&environment).unwrap();
        super::configure_session(builder, Some("cpu")).unwrap();
        let info = ort::info();
        assert!(!info.is_empty());
        eprintln!("Pinned runtime build information: {info}");
    }
    #[test]
    fn cancelled_item_admission_never_calls_inference() {
        let result = super::collect_checked(
            [1, 2],
            |_| Err("cancel".into()),
            |_| -> Result<Option<i32>, String> { panic!("cancelled inference") },
        );
        assert_eq!(result.unwrap_err(), "cancel");
    }
    #[test]
    fn generation_change_after_one_item_discards_results_and_skips_next() {
        let (fence, invalidate) = crate::ai_index::test_generation_fence();
        let mut calls = 0;
        let result = super::collect_checked(
            [1, 2, 3],
            |_| fence.inference_checkpoint(),
            |item| {
                calls += 1;
                invalidate();
                Ok(Some(item))
            },
        );
        assert!(result.is_err());
        assert_eq!(calls, 1);
    }
    #[test]
    fn current_items_preserve_order_skips_and_errors() {
        let items = super::collect_checked(
            [1, 2, 3],
            |_| Ok(()),
            |item| Ok((item != 2).then_some(item)),
        )
        .unwrap();
        assert_eq!(items, [1, 3]);
        let error = super::collect_checked(
            [1],
            |_| Ok(()),
            |_| Err::<Option<i32>, _>("model error".into()),
        )
        .unwrap_err();
        assert_eq!(error, "model error");
    }
    #[test]
    fn inference_environment_is_reusable_and_shared_across_threads() {
        let threads: Vec<_> = (0..4)
            .map(|_| std::thread::spawn(|| super::environment().map(|_| ())))
            .collect();
        for thread in threads {
            thread.join().unwrap().unwrap();
        }
        super::environment().unwrap();
    }

    #[test]
    fn accepts_known_device_preferences() {
        assert_eq!(normalized_device(None).unwrap(), "auto");
        assert_eq!(normalized_device(Some("auto")).unwrap(), "auto");
        assert_eq!(normalized_device(Some("cpu")).unwrap(), "cpu");
    }

    #[test]
    fn rejects_unknown_device_preferences() {
        assert!(normalized_device(Some("cuda")).is_err());
    }
}
