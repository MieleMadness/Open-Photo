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
        "auto" => configure_directml(builder, DirectML::default().build().fail_silently()),
        _ => unreachable!(),
    }
}

/// Verify once, then reuse the same owned bytes for at most two fresh sessions.
/// Model hash, bundle and input/output contract failures are not retry triggers.
pub(crate) fn model_session(
    kind: &str,
    device: Option<&str>,
) -> Result<ort::session::Session, String> {
    let device = normalized_device(device)?;
    let model = crate::ai_models::verified_model_bytes(kind)?;
    let environment = environment()?;
    session_attempts(Some(device), |selected| {
        let builder = ort::session::Session::builder(&environment).map_err(|e| e.to_string())?;
        let mut builder = configure_session(builder, Some(selected))?;
        builder
            .commit_from_memory(&model)
            .map_err(|e| e.to_string())
    })
}

fn session_attempts<T>(
    device: Option<&str>,
    mut attempt: impl FnMut(&str) -> Result<T, String>,
) -> Result<T, String> {
    let selected = normalized_device(device)?;
    match attempt(selected) {
        Ok(session) => Ok(session),
        Err(first) if selected == "auto" => attempt("cpu").map_err(|cpu| {
            format!("Automatic session initialization failed: {first}; CPU retry failed: {cpu}")
        }),
        Err(error) => Err(error),
    }
}

fn configure_directml(
    builder: SessionBuilder,
    provider: ort::ep::ExecutionProviderDispatch,
) -> Result<SessionBuilder, String> {
    // DirectML requires memory patterns disabled and sequential execution.
    // fail_silently handles registration failure, not invalid session options.
    let builder = builder
        .with_memory_pattern(false)
        .map_err(|e| format!("Unable to disable DirectML memory patterns: {e}"))?
        .with_parallel_execution(false)
        .map_err(|e| format!("Unable to select DirectML sequential execution: {e}"))?;
    builder
        .with_execution_providers([provider])
        .map_err(|e| format!("Unable to configure DirectML execution provider: {e}"))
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
    fn automatic_initialization_retries_cpu_once_and_preserves_both_errors() {
        let mut modes = Vec::new();
        let recovered = super::session_attempts(None, |mode| {
            modes.push(mode.to_owned());
            if mode == "auto" {
                Err("device unavailable".into())
            } else {
                Ok(42)
            }
        })
        .unwrap();
        assert_eq!(recovered, 42);
        assert_eq!(modes, ["auto", "cpu"]);
        let mut calls = 0;
        let error = super::session_attempts::<()>(Some("auto"), |mode| {
            calls += 1;
            Err(format!("{mode} failed"))
        })
        .unwrap_err();
        assert_eq!(calls, 2);
        assert!(error.contains("auto failed") && error.contains("cpu failed"));
    }

    #[test]
    fn successful_auto_and_explicit_cpu_never_retry_and_invalid_preference_never_attempts() {
        let mut calls = 0;
        super::session_attempts(Some("auto"), |_| {
            calls += 1;
            Ok(())
        })
        .unwrap();
        assert_eq!(calls, 1);
        calls = 0;
        assert!(super::session_attempts::<()>(Some("cpu"), |_| {
            calls += 1;
            Err("CPU error".into())
        })
        .is_err());
        assert_eq!(calls, 1);
        calls = 0;
        assert!(super::session_attempts::<()>(Some("cuda"), |_| {
            calls += 1;
            Ok(())
        })
        .is_err());
        assert_eq!(calls, 0);
    }

    #[test]
    #[ignore = "explicit synthetic CPU/automatic inference with cached public models and ORT profiles"]
    fn automatic_semantic_provider_acceptance() {
        use std::collections::BTreeMap;
        use std::io::Write;
        if let Some(directory) = std::env::var_os("OPENPHOTO_AI_BUNDLE_DIRECTORY") {
            crate::ai_models::configure_bundled_directory(directory.into());
        }
        // Require bundled assets explicitly; never probe a user's custom-model store.
        let directory = std::env::var_os("OPENPHOTO_AI_BUNDLE_DIRECTORY")
            .expect("Supply the prepared public model directory");
        for name in [
            "semantic.onnx",
            "semantic-text.onnx",
            "semantic-tokenizer.json",
        ] {
            assert!(std::path::Path::new(&directory).join(name).is_file());
        }
        let output = std::path::PathBuf::from(
            std::env::var_os("OPENPHOTO_AI_PROVIDER_OUTPUT")
                .expect("Supply a new evidence directory with an existing parent"),
        );
        std::fs::create_dir(&output).unwrap();
        let source = output.join("generated-gradient.png");
        image::RgbImage::from_fn(64, 48, |x, y| {
            image::Rgb([(x * 4) as u8, (y * 5) as u8, 120])
        })
        .save(&source)
        .unwrap();
        let original = std::fs::read(&source).unwrap();
        let root = output.to_str().unwrap();
        let path = source.to_str().unwrap();
        let environment = super::environment().unwrap();
        let model = crate::ai_models::verified_model_bytes("semantic").unwrap();
        let mut images = Vec::new();
        let mut texts = Vec::new();
        let mut providers = BTreeMap::new();
        // An invalid adapter must fail registration when errors are requested.
        assert!(super::configure_directml(
            ort::session::Session::builder(&environment).unwrap(),
            super::DirectML::default()
                .with_device_id(-1)
                .build()
                .error_on_failure(),
        )
        .is_err());
        for device in [
            "cpu",
            "auto",
            "registration_failure",
            "session_creation_failure",
        ] {
            let builder = ort::session::Session::builder(&environment)
                .unwrap()
                .with_profiling(output.join(format!("{device}-vision")))
                .unwrap();
            let mut session = if device == "session_creation_failure" {
                let mut modes = Vec::new();
                let session = super::session_attempts(Some("auto"), |selected| {
                    modes.push(selected.to_owned());
                    if selected == "auto" {
                        return Err("Injected automatic session initialization failure".into());
                    }
                    let builder = ort::session::Session::builder(&environment)
                        .map_err(|e| e.to_string())?
                        .with_profiling(output.join("session_creation_failure-vision"))
                        .map_err(|e| e.to_string())?;
                    let mut builder = super::configure_session(builder, Some(selected))?;
                    builder
                        .commit_from_memory(&model)
                        .map_err(|e| e.to_string())
                })
                .unwrap();
                assert_eq!(modes, ["auto", "cpu"]);
                session
            } else {
                let mut builder = if device == "registration_failure" {
                    super::configure_directml(
                        builder,
                        super::DirectML::default()
                            .with_device_id(-1)
                            .build()
                            .fail_silently(),
                    )
                    .unwrap()
                } else {
                    super::configure_session(builder, Some(device)).unwrap()
                };
                builder.commit_from_memory(&model).unwrap()
            };
            let result =
                crate::ai_inference::run_semantic_image_with_session(&mut session, root, path)
                    .unwrap();
            let profile = session.end_profiling().unwrap();
            let events: Vec<serde_json::Value> =
                serde_json::from_slice(&std::fs::read(profile).unwrap()).unwrap();
            let mut counts = BTreeMap::<String, usize>::new();
            for event in events {
                if event["cat"] == "Node" {
                    if let Some(provider) = event["args"]["provider"].as_str() {
                        *counts.entry(provider.to_owned()).or_default() += 1;
                    }
                }
            }
            assert!(!counts.is_empty(), "Profiling must identify executed nodes");
            assert!(counts.keys().all(|name| matches!(
                name.as_str(),
                "CPUExecutionProvider" | "DmlExecutionProvider"
            )));
            if device != "auto" {
                assert_eq!(
                    counts.keys().collect::<Vec<_>>(),
                    vec!["CPUExecutionProvider"]
                );
            }
            providers.insert(device, counts);
            images.push(result.values);
            drop(session);
            if matches!(device, "cpu" | "auto") {
                texts.push(
                    crate::ai_text::run_semantic_text("a colorful gradient", Some(device)).unwrap(),
                );
            }
        }
        let space = crate::ai_models::semantic_embedding_space().unwrap();
        let cosine = |left: &[f32], right: &[f32]| {
            let left: Vec<f64> = left.iter().map(|v| f64::from(*v)).collect();
            let right: Vec<f64> = right.iter().map(|v| f64::from(*v)).collect();
            space.similarity(&left, &space, &right).unwrap()
        };
        let image_similarity = cosine(&images[0], &images[1]);
        let text_similarity = cosine(&texts[0], &texts[1]);
        assert!(image_similarity > 0.999);
        assert!(text_similarity > 0.999);
        let fallback_similarity = cosine(&images[0], &images[2]);
        assert!(fallback_similarity > 0.999);
        let initialization_fallback_similarity = cosine(&images[0], &images[3]);
        assert!(initialization_fallback_similarity > 0.999);
        let cpu_score = cosine(&images[0], &texts[0]);
        let automatic_score = cosine(&images[1], &texts[1]);
        assert!((cpu_score - automatic_score).abs() < 0.005);
        assert_eq!(std::fs::read(&source).unwrap(), original);
        let report = serde_json::json!({
            "app_version":env!("CARGO_PKG_VERSION"), "debug_assertions":cfg!(debug_assertions),
            "vision_executed_node_providers":providers, "image_cpu_auto_similarity":image_similarity,
            "text_cpu_auto_similarity":text_similarity, "cpu_score":cpu_score, "automatic_score":automatic_score,
            "registration_failure_cpu_similarity":fallback_similarity,
            "session_creation_failure_cpu_similarity":initialization_fallback_similarity,
            "source_unchanged":true, "provider_api_available":super::directml_available(),
            "scope":"Synthetic CPU/automatic/registration/initialization-fallback comparison; initialization fault is injected; profiles cover vision only; not accuracy, full GPU coverage or recovery after inference failure"
        });
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output.join("acceptance.json"))
            .unwrap();
        file.write_all(&serde_json::to_vec_pretty(&report).unwrap())
            .unwrap();
    }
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
