//! Local AI execution-provider policy.
//! Automatic mode prefers Windows DirectML and always permits CPU fallback.
use ort::ep::{DirectML, ExecutionProvider};
use ort::session::builder::SessionBuilder;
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
        "cpu" => Ok(builder),
        "auto" => builder
            .with_execution_providers([DirectML::default().build().fail_silently()])
            .map_err(|e| format!("Unable to configure DirectML execution provider: {e}")),
        _ => unreachable!(),
    }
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
    }
}

#[cfg(test)]
mod tests {
    use super::normalized_device;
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
            |_| fence.check(),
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
