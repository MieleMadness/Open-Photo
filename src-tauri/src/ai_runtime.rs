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
    model_session_outcome(kind, device).map(|(session, _)| session)
}

fn model_session_outcome(
    kind: &str,
    device: Option<&str>,
) -> Result<(ort::session::Session, bool), String> {
    let device = normalized_device(device)?;
    let model = crate::ai_models::verified_model_bytes(kind)?;
    let environment = environment()?;
    session_attempts(Some(device), |selected| {
        let builder = ort::session::Session::builder(&environment).map_err(|e| e.to_string())?;
        let mut builder = configure_session(builder, Some(selected))?;
        builder
            .commit_from_memory(&model)
            .map(|session| (session, selected == "cpu"))
            .map_err(|e| e.to_string())
    })
}

pub(crate) enum InferenceFailure {
    Run(String),
    Other(String),
}

impl From<String> for InferenceFailure {
    fn from(error: String) -> Self {
        Self::Other(error)
    }
}

impl std::fmt::Display for InferenceFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Run(error) | Self::Other(error) => f.write_str(error),
        }
    }
}

struct InferenceState<S> {
    session: Option<S>,
    may_recover: bool,
}

impl<S> InferenceState<S> {
    fn infer<T>(
        &mut self,
        mut attempt: impl FnMut(&mut S) -> Result<T, InferenceFailure>,
        rebuild_cpu: impl FnOnce() -> Result<S, String>,
    ) -> Result<T, String> {
        let first = attempt(
            self.session
                .as_mut()
                .ok_or("AI session unavailable after failed CPU recovery")?,
        );
        match first {
            Ok(value) => Ok(value),
            Err(InferenceFailure::Run(first)) if self.may_recover => {
                self.may_recover = false;
                // Release the failed session before loading another model/session.
                drop(self.session.take());
                let cpu = rebuild_cpu().map_err(|error| format!("Automatic inference failed: {first}; CPU recovery initialization failed: {error}"))?;
                self.session = Some(cpu);
                attempt(self.session.as_mut().unwrap()).map_err(|error| {
                    format!(
                        "Automatic inference failed: {first}; CPU inference retry failed: {error}"
                    )
                })
            }
            Err(error) => Err(error.to_string()),
        }
    }
}

pub(crate) struct RecoverableSession {
    kind: &'static str,
    state: InferenceState<ort::session::Session>,
    #[cfg(test)]
    injected_execution_failure: bool,
}

pub(crate) struct F32Output {
    pub name: String,
    pub shape: Vec<i64>,
    pub values: Vec<f32>,
}

impl RecoverableSession {
    pub(crate) fn new(kind: &'static str, device: Option<&str>) -> Result<Self, String> {
        let (session, cpu) = model_session_outcome(kind, device)?;
        Ok(Self {
            kind,
            state: InferenceState {
                session: Some(session),
                may_recover: !cpu,
            },
            #[cfg(test)]
            injected_execution_failure: false,
        })
    }

    pub(crate) fn infer<T>(
        &mut self,
        mut attempt: impl FnMut(&mut ort::session::Session) -> Result<T, InferenceFailure>,
    ) -> Result<T, String> {
        let kind = self.kind;
        // Reverify the approved slot when rebuilding, without retaining a large
        // second model buffer for the lifetime of an indexing batch.
        #[cfg(test)]
        let injected = &mut self.injected_execution_failure;
        self.state.infer(
            |session| {
                #[cfg(test)]
                if std::mem::take(injected) {
                    return Err(InferenceFailure::Run(
                        "Injected test-only execution failure".into(),
                    ));
                }
                attempt(session)
            },
            || model_session(kind, Some("cpu")),
        )
    }

    pub(crate) fn validate(
        &self,
        check: impl FnOnce(&ort::session::Session) -> Result<(), String>,
    ) -> Result<(), String> {
        check(
            self.state
                .session
                .as_ref()
                .ok_or("AI session unavailable")?,
        )
    }

    pub(crate) fn run_f32(
        &mut self,
        shape: [usize; 4],
        values: &[f32],
        label: &str,
    ) -> Result<Vec<F32Output>, String> {
        self.infer(|session| {
            if session.inputs().len() != 1 {
                return Err(InferenceFailure::Other(format!(
                    "{label} must expose one input"
                )));
            }
            let names: Vec<String> = session
                .outputs()
                .iter()
                .map(|output| output.name().to_owned())
                .collect();
            let tensor =
                ort::value::Tensor::from_array((shape, values.to_vec().into_boxed_slice()))
                    .map_err(|e| e.to_string())?;
            let outputs = session
                .run(ort::inputs![tensor])
                .map_err(|e| InferenceFailure::Run(format!("{label} inference failed: {e}")))?;
            if outputs.len() != names.len() {
                return Err(InferenceFailure::Other(format!(
                    "{label} returned unexpected outputs"
                )));
            }
            let mut result = Vec::with_capacity(outputs.len());
            for (index, name) in names.into_iter().enumerate() {
                let (dimensions, data) = outputs[index]
                    .try_extract_tensor::<f32>()
                    .map_err(|e| format!("{label} output is not float32: {e}"))?;
                if data.iter().any(|value| !value.is_finite()) {
                    return Err(InferenceFailure::Other(format!(
                        "{label} output is nonfinite"
                    )));
                }
                result.push(F32Output {
                    name,
                    shape: dimensions.iter().copied().collect(),
                    values: data.to_vec(),
                });
            }
            Ok(result)
        })
    }

    #[cfg(test)]
    pub(crate) fn inject_execution_failure_for_test(&mut self) -> bool {
        if !self.state.may_recover {
            return false;
        }
        self.injected_execution_failure = true;
        true
    }

    #[cfg(test)]
    pub(crate) fn compare_stage_for_test(
        kind: &'static str,
        shape: [usize; 4],
        values: &[f32],
        output: &std::path::Path,
    ) -> serde_json::Value {
        let mut results = Vec::new();
        let mut runs = serde_json::Map::new();
        for device in ["cpu", "auto"] {
            let mut captured = None;
            let run = Self::profile_stage_for_test(
                kind,
                device,
                &output.join(format!("{kind}-{device}")),
                |session| {
                    captured = Some(session.run_f32(shape, values, kind)?);
                    Ok(())
                },
            );
            runs.insert(device.into(), run);
            results.push(captured);
        }
        let comparison = (|| -> Result<serde_json::Value, String> {
            if !runs.values().all(|run| run["success"] == true) {
                return Err("A provider run failed".into());
            }
            let cpu = results[0].as_ref().ok_or("CPU outputs unavailable")?;
            let auto = results[1].as_ref().ok_or("Automatic outputs unavailable")?;
            if cpu.len() != auto.len() {
                return Err("Output counts differ".into());
            }
            let mut count = 0usize;
            let mut outside = 0usize;
            let mut maximum = 0.0f64;
            let (mut aa, mut bb, mut ab) = (0.0f64, 0.0f64, 0.0f64);
            for (left, right) in cpu.iter().zip(auto) {
                if left.name != right.name
                    || left.shape != right.shape
                    || left.values.len() != right.values.len()
                {
                    return Err("Output contracts differ".into());
                }
                for (&a, &b) in left.values.iter().zip(&right.values) {
                    let (a, b) = (f64::from(a), f64::from(b));
                    let error = (a - b).abs();
                    maximum = maximum.max(error);
                    count += 1;
                    if error > 0.001 + 0.001 * a.abs() {
                        outside += 1;
                    }
                    aa += a * a;
                    bb += b * b;
                    ab += a * b;
                }
            }
            let cosine = if aa > 0.0 && bb > 0.0 {
                Some((ab / (aa.sqrt() * bb.sqrt())).clamp(-1.0, 1.0))
            } else {
                None
            };
            let embedding_ok = kind != "face_embedder" || cosine.is_some_and(|value| value > 0.999);
            Ok(
                serde_json::json!({"within_tolerance":count>0&&outside==0&&embedding_ok,"values_compared":count,"outside_tolerance":outside,"max_absolute_error":maximum,"absolute_tolerance":0.001,"relative_tolerance":0.001,"raw_output_cosine":cosine}),
            )
        })();
        match comparison {
            Ok(comparison) => serde_json::json!({"runs":runs,"comparison":comparison}),
            Err(error) => {
                serde_json::json!({"runs":runs,"comparison":{"within_tolerance":false,"error":error}})
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn profile_stage_for_test(
        kind: &'static str,
        device: &str,
        prefix: &std::path::Path,
        run: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> serde_json::Value {
        let attempt = || -> Result<serde_json::Value, String> {
            let model = crate::ai_models::verified_model_bytes(kind)?;
            let environment = environment()?;
            let builder = ort::session::Session::builder(&environment)
                .map_err(|e| e.to_string())?
                .with_profiling(prefix)
                .map_err(|e| e.to_string())?;
            let mut builder = configure_session(builder, Some(device))?;
            let session = builder
                .commit_from_memory(&model)
                .map_err(|e| e.to_string())?;
            drop(model);
            // Disable recovery in this diagnostic: never attribute a replacement
            // CPU session's work to the original automatic session's profile.
            let mut wrapper = Self {
                kind,
                state: InferenceState {
                    session: Some(session),
                    may_recover: false,
                },
                injected_execution_failure: false,
            };
            let result = run(&mut wrapper);
            let file = wrapper
                .state
                .session
                .as_mut()
                .unwrap()
                .end_profiling()
                .map_err(|e| e.to_string())?;
            let events: Vec<serde_json::Value> =
                serde_json::from_slice(&std::fs::read(&file).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            let mut providers = std::collections::BTreeMap::<String, usize>::new();
            for event in events {
                if event["cat"] == "Node" {
                    if let Some(provider) = event["args"]["provider"].as_str() {
                        *providers.entry(provider.to_owned()).or_default() += 1;
                    }
                }
            }
            let success = result.is_ok() && !providers.is_empty();
            Ok(
                serde_json::json!({"success":success,"error":result.err(),"executed_node_providers":providers,"profile":std::path::Path::new(&file).file_name().unwrap().to_string_lossy(),"recovery_disabled":true}),
            )
        };
        attempt().unwrap_or_else(|error| serde_json::json!({"success":false,"error":error,"executed_node_providers":{},"recovery_disabled":true}))
    }

    #[cfg(test)]
    pub(crate) fn recovery_exhausted_for_test(&self) -> bool {
        !self.state.may_recover
    }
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
    fn inference_recovery_drops_failed_session_and_stays_on_cpu() {
        use std::{cell::Cell, rc::Rc};
        struct FakeSession {
            cpu: bool,
            dropped: Rc<Cell<bool>>,
        }
        impl Drop for FakeSession {
            fn drop(&mut self) {
                if !self.cpu {
                    self.dropped.set(true);
                }
            }
        }
        let dropped = Rc::new(Cell::new(false));
        let mut state = super::InferenceState {
            session: Some(FakeSession {
                cpu: false,
                dropped: dropped.clone(),
            }),
            may_recover: true,
        };
        let mut attempts = 0;
        let value = state
            .infer(
                |session| {
                    attempts += 1;
                    if session.cpu {
                        Ok(512)
                    } else {
                        Err(super::InferenceFailure::Run("device lost".into()))
                    }
                },
                || {
                    assert!(
                        dropped.get(),
                        "Failed GPU session must be dropped before CPU allocation"
                    );
                    Ok(FakeSession {
                        cpu: true,
                        dropped: dropped.clone(),
                    })
                },
            )
            .unwrap();
        assert_eq!(value, 512);
        assert_eq!(attempts, 2);
        assert!(!state.may_recover);
        assert!(state
            .infer(
                |session| Ok(session.cpu),
                || panic!("Must retain CPU session for later images")
            )
            .unwrap());
        assert_eq!(
            state
                .infer::<()>(
                    |_| Err(super::InferenceFailure::Run("CPU failed".into())),
                    || panic!("No repeated CPU rebuild")
                )
                .unwrap_err(),
            "CPU failed"
        );
    }

    #[test]
    fn cpu_inference_and_non_execution_failures_do_not_retry() {
        for (may_recover, failure) in [
            (false, super::InferenceFailure::Run("CPU error".into())),
            (
                true,
                super::InferenceFailure::Other("Invalid output".into()),
            ),
        ] {
            let mut state = super::InferenceState {
                session: Some(1),
                may_recover,
            };
            let mut failure = Some(failure);
            assert!(state
                .infer::<()>(
                    |_| Err(failure.take().unwrap()),
                    || panic!("This failure must not rebuild")
                )
                .is_err());
            assert!(state.session.is_some());
            assert_eq!(state.may_recover, may_recover);
        }
    }

    #[test]
    fn failed_cpu_recovery_preserves_errors_and_does_not_loop() {
        let mut state = super::InferenceState {
            session: Some(1),
            may_recover: true,
        };
        let error = state
            .infer::<()>(
                |_| Err(super::InferenceFailure::Run("GPU failed".into())),
                || Err("Model verification failed".into()),
            )
            .unwrap_err();
        assert!(error.contains("GPU failed") && error.contains("Model verification failed"));
        assert!(state.session.is_none());
        assert!(state
            .infer::<()>(
                |_| panic!("Failed state cannot execute"),
                || panic!("Failed state cannot rebuild")
            )
            .is_err());
        let mut state = super::InferenceState {
            session: Some(false),
            may_recover: true,
        };
        let error = state
            .infer::<()>(
                |cpu| {
                    Err(super::InferenceFailure::Run(
                        if *cpu { "CPU failed" } else { "GPU failed" }.into(),
                    ))
                },
                || Ok(true),
            )
            .unwrap_err();
        assert!(error.contains("GPU failed") && error.contains("CPU failed"));
        assert!(!state.may_recover);
    }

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
        let mut recovery = super::RecoverableSession::new("semantic", Some("auto")).unwrap();
        let mut inject = true;
        let recovered = recovery
            .infer(|session| {
                if inject {
                    inject = false;
                    return Err(super::InferenceFailure::Run(
                        "Injected execution failure".into(),
                    ));
                }
                crate::ai_inference::run_semantic_image_with_session(session, root, path)
                    .map_err(super::InferenceFailure::Other)
            })
            .unwrap();
        assert!(!recovery.state.may_recover);
        let execution_recovery_similarity = cosine(&images[0], &recovered.values);
        assert!(execution_recovery_similarity > 0.999);
        let following = recovery
            .infer(|session| {
                crate::ai_inference::run_semantic_image_with_session(session, root, path)
                    .map_err(super::InferenceFailure::Other)
            })
            .unwrap();
        assert!(cosine(&images[0], &following.values) > 0.999);
        assert_eq!(std::fs::read(&source).unwrap(), original);
        let report = serde_json::json!({
            "app_version":env!("CARGO_PKG_VERSION"), "debug_assertions":cfg!(debug_assertions),
            "vision_executed_node_providers":providers, "image_cpu_auto_similarity":image_similarity,
            "text_cpu_auto_similarity":text_similarity, "cpu_score":cpu_score, "automatic_score":automatic_score,
            "registration_failure_cpu_similarity":fallback_similarity,
            "session_creation_failure_cpu_similarity":initialization_fallback_similarity,
            "execution_failure_cpu_similarity":execution_recovery_similarity,
            "following_image_uses_recovered_session":true,
            "source_unchanged":true, "provider_api_available":super::directml_available(),
            "scope":"Synthetic semantic recovery; initialization/execution faults injected at shared boundaries; provider profiles cover baseline vision cases only; not accuracy, hardware device loss or face/OCR execution recovery"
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
