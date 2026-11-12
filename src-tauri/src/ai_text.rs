//! Offline native EmbeddingGemma 2 text queries in the active image/video space.
use serde::Serialize;
#[derive(Serialize)]
pub struct TextInferenceResult {
    tokens: usize,
    values: Vec<f32>,
}
pub(crate) fn run_semantic_text(query: &str, device: Option<&str>) -> Result<Vec<f32>, String> {
    crate::ai_gemma::validate_query(query)?;
    let mut session = crate::ai_gemma::GemmaSession::new_query(
        &crate::ai_models::gemma_bundle_directory()?,
        device,
    )?;
    session.query(query)
}
#[tauri::command]
pub fn ai_run_semantic_text(
    query: String,
    device: Option<String>,
) -> Result<TextInferenceResult, String> {
    crate::ai_gemma::validate_query(&query)?;
    let mut session = crate::ai_gemma::GemmaSession::new_query(
        &crate::ai_models::gemma_bundle_directory()?,
        device.as_deref(),
    )?;
    let tokens = session.query_token_count(&query)?;
    Ok(TextInferenceResult {
        tokens,
        values: session.query(&query)?,
    })
}
