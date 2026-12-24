//! Native CPU EmbeddingGemma 2 semantic image inference.
use serde::Serialize;
#[derive(Serialize)]
pub struct InferenceResult {
    pub(crate) output_shape: Vec<i64>,
    pub(crate) values: Vec<f32>,
    #[serde(skip)]
    pub(crate) model_key: String,
}
pub(crate) fn semantic_image_session(
    device: Option<&str>,
) -> Result<crate::ai_gemma::GemmaSession, String> {
    crate::ai_runtime::normalized_device(device)?;
    crate::ai_gemma::GemmaSession::new(&crate::ai_models::gemma_bundle_directory()?, device)
}
pub(crate) fn semantic_image_session_checked(
    device: Option<&str>,
    mut check: impl FnMut() -> Result<(), String>,
) -> Result<crate::ai_gemma::GemmaSession, String> {
    crate::ai_runtime::normalized_device(device)?;
    check()?;
    crate::ai_gemma::GemmaSession::new_checked(
        &crate::ai_models::gemma_bundle_directory()?,
        device,
        |_| check(),
    )
}
pub(crate) fn run_semantic_dynamic(
    session: &mut crate::ai_gemma::GemmaSession,
    image: image::DynamicImage,
) -> Result<InferenceResult, String> {
    Ok(InferenceResult {
        values: session.image(image)?,
        output_shape: vec![1, 512],
        model_key: session.model_key(),
    })
}
pub(crate) fn run_semantic_image_with_session(
    session: &mut crate::ai_gemma::GemmaSession,
    root: &str,
    path: &str,
) -> Result<InferenceResult, String> {
    let source = crate::safe_media_path(root, path)?;
    run_semantic_dynamic(session, crate::image_decode::decode(&source)?)
}
pub(crate) fn run_semantic_dynamic_checked(
    session: &mut crate::ai_gemma::GemmaSession,
    image: image::DynamicImage,
    cancelled: &(impl Fn() -> bool + Sync),
    check: impl FnMut(miele_photo_ai_native::Checkpoint) -> Result<(), String>,
) -> Result<InferenceResult, String> {
    Ok(InferenceResult {
        values: session.image_until(image, cancelled, check)?,
        output_shape: vec![1, 512],
        model_key: session.model_key(),
    })
}
pub(crate) fn run_semantic_image_with_session_checked(
    session: &mut crate::ai_gemma::GemmaSession,
    root: &str,
    path: &str,
    cancelled: &(impl Fn() -> bool + Sync),
    mut check: impl FnMut() -> Result<(), String>,
) -> Result<InferenceResult, String> {
    check()?;
    let source = crate::safe_media_path(root, path)?;
    check()?;
    let image = crate::image_decode::decode(&source)?;
    check()?;
    run_semantic_dynamic_checked(session, image, cancelled, |_| check())
}
pub(crate) fn run_semantic_image(
    root: String,
    path: String,
    device: Option<String>,
) -> Result<InferenceResult, String> {
    let mut session = semantic_image_session(device.as_deref())?;
    run_semantic_image_with_session(&mut session, &root, &path)
}
#[tauri::command]
pub async fn ai_run_semantic_image(
    root: String,
    path: String,
    device: Option<String>,
) -> Result<InferenceResult, String> {
    crate::ai_runtime::normalized_device(device.as_deref())?;
    crate::ai_work_gate::direct(move || run_semantic_image(root, path, device)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelled_session_admission_stops_before_bundle_lookup() {
        let error =
            semantic_image_session_checked(Some("cpu"), || Err("cancel before models".into()))
                .err()
                .unwrap();
        assert_eq!(error, "cancel before models");
        let error = semantic_image_session_checked(Some("cuda"), || panic!("invalid device"))
            .err()
            .unwrap();
        assert!(error.contains("preference"));
    }
    #[test]
    fn internal_admission_key_does_not_change_image_ipc_contract() {
        let result = InferenceResult {
            output_shape: vec![1, 512],
            values: vec![1.],
            model_key: "internal-only".into(),
        };
        assert_eq!(
            serde_json::to_value(result).unwrap(),
            serde_json::json!({"output_shape":[1,512],"values":[1.]})
        );
        assert!(semantic_image_session(Some("cuda"))
            .err()
            .unwrap()
            .contains("preference"));
    }
}
