//! Local AI execution-provider policy.
//! Automatic mode prefers Windows DirectML and always permits CPU fallback.
use ort::ep::{DirectML, ExecutionProvider};
use ort::session::builder::SessionBuilder;
use serde::Serialize;
use std::sync::OnceLock;

pub(crate) fn normalize_semantic_embedding(data: &[f32]) -> Result<Vec<f32>, String> {
    let values: Vec<f64> = data.iter().map(|value| f64::from(*value)).collect();
    local_ai_contract::validate_vector(&values, 512).map_err(|error| error.to_string())?;
    let norm = values.iter().map(|value| value * value).sum::<f64>().sqrt();
    Ok(values.iter().map(|value| (value / norm) as f32).collect())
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
    match normalized_device(device)? {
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
    fn semantic_outputs_reject_invalid_values_and_normalize_large_finite_values() {
        for bad in [
            vec![0.0; 512],
            vec![f32::NAN; 512],
            vec![f32::INFINITY; 512],
            vec![1.0; 511],
        ] {
            assert!(super::normalize_semantic_embedding(&bad).is_err());
        }
        let input = vec![f32::MAX; 512];
        let output = super::normalize_semantic_embedding(&input).unwrap();
        assert!(output.iter().all(|value| value.is_finite() && *value > 0.0));
        assert!((output.iter().map(|value| value * value).sum::<f32>() - 1.0).abs() < 1e-5);
        assert!(input.iter().all(|value| *value == f32::MAX));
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
