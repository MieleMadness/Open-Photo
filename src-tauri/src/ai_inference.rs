//! Native CPU EmbeddingGemma 2 semantic image inference.
use serde::Serialize;
#[derive(Serialize)]
pub struct InferenceResult {
    pub(crate) output_shape: Vec<i64>,
    pub(crate) values: Vec<f32>,
}
pub(crate) fn semantic_image_session(
    device: Option<&str>,
) -> Result<crate::ai_gemma::GemmaSession, String> {
    crate::ai_gemma::GemmaSession::new(&crate::ai_models::gemma_bundle_directory()?, device)
}
pub(crate) fn run_semantic_dynamic(
    session: &mut crate::ai_gemma::GemmaSession,
    image: image::DynamicImage,
) -> Result<InferenceResult, String> {
    Ok(InferenceResult {
        values: session.image(image)?,
        output_shape: vec![1, 512],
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
pub(crate) fn run_semantic_image(
    root: String,
    path: String,
    device: Option<String>,
) -> Result<InferenceResult, String> {
    let mut session = semantic_image_session(device.as_deref())?;
    run_semantic_image_with_session(&mut session, &root, &path)
}
#[tauri::command]
pub fn ai_run_semantic_image(
    root: String,
    path: String,
    device: Option<String>,
) -> Result<InferenceResult, String> {
    run_semantic_image(root, path, device)
}
