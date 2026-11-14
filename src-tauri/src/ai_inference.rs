//! CPU-first local ONNX inference for the supported semantic image model.
use ort::session::Session;
use serde::Serialize;

#[derive(Serialize)]
pub struct InferenceResult {
    pub(crate) output_shape: Vec<i64>,
    pub(crate) values: Vec<f32>,
}

pub(crate) fn semantic_image_session(
    device: Option<&str>,
) -> Result<crate::ai_runtime::RecoverableSession, String> {
    crate::ai_models::validate_supported_clip_vision()?;
    crate::ai_runtime::RecoverableSession::new("semantic", device)
        .map_err(|e| format!("Cannot load semantic ONNX model: {e}"))
}

fn run_prepared(
    session: &mut Session,
    values: &[f32],
) -> Result<InferenceResult, crate::ai_runtime::InferenceFailure> {
    use crate::ai_runtime::InferenceFailure;
    if session.inputs().len() != 1 {
        return Err(InferenceFailure::Other(
            "Semantic model must expose exactly one image input".into(),
        ));
    }
    let tensor =
        ort::value::Tensor::from_array(([1usize, 3, 224, 224], values.to_vec().into_boxed_slice()))
            .map_err(|e| e.to_string())?;
    let outputs = session
        .run(ort::inputs![tensor])
        .map_err(|e| InferenceFailure::Run(format!("Semantic inference failed: {e}")))?;
    if outputs.len() == 0 {
        return Err(InferenceFailure::Other(
            "Semantic model returned no outputs".into(),
        ));
    }
    let (shape, data) = outputs[0]
        .try_extract_tensor::<f32>()
        .map_err(|e| format!("Semantic model output is not a float tensor: {e}"))?;
    if data.len() != 512 {
        return Err(InferenceFailure::Other(
            "Supported OpenCLIP vision model must return a 512-value embedding".into(),
        ));
    }
    let values = crate::ai_runtime::normalize_semantic_embedding(data)?;
    Ok(InferenceResult {
        output_shape: shape.iter().copied().collect(),
        values,
    })
}

#[cfg(test)]
pub(crate) fn run_semantic_image_with_session(
    session: &mut Session,
    root: &str,
    path: &str,
) -> Result<InferenceResult, String> {
    let values = crate::ai_preprocess::prepare_tensor(root, path)?;
    run_prepared(session, &values).map_err(|e| e.to_string())
}

pub(crate) fn run_semantic_image_recoverable(
    session: &mut crate::ai_runtime::RecoverableSession,
    root: &str,
    path: &str,
) -> Result<InferenceResult, String> {
    // Decode/check once. A retry must use identical prepared pixels.
    let values = crate::ai_preprocess::prepare_tensor(root, path)?;
    session.infer(|session| run_prepared(session, &values))
}

/// Run one installed semantic ONNX model against one library image.
pub(crate) fn run_semantic_image(
    root: String,
    path: String,
    device: Option<String>,
) -> Result<InferenceResult, String> {
    let mut session = semantic_image_session(device.as_deref())?;
    run_semantic_image_recoverable(&mut session, &root, &path)
}

#[tauri::command]
pub fn ai_run_semantic_image(
    root: String,
    path: String,
    device: Option<String>,
) -> Result<InferenceResult, String> {
    run_semantic_image(root, path, device)
}
