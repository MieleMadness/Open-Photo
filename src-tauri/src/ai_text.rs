//! Offline native EmbeddingGemma 2 text queries in the active image/video space.
#[cfg(test)]
#[path = "ai_text_checkpoint_tests.rs"]
mod checkpoint_tests;
use serde::Serialize;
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
    let mut session = crate::ai_gemma::GemmaSession::new_query_checked(
        &crate::ai_models::gemma_bundle_directory()?,
        device,
        &mut check,
    )?;
    let tokens = session.query_token_count(query)?;
    Ok(TextInferenceResult {
        tokens,
        values: session.query_checked(query, check)?,
        model_key: session.model_key(),
    })
}
#[tauri::command]
pub async fn ai_run_semantic_text(
    query: String,
    device: Option<String>,
) -> Result<TextInferenceResult, String> {
    crate::ai_gemma::validate_query(&query)?;
    crate::ai_runtime::normalized_device(device.as_deref())?;
    crate::ai_work_gate::direct(move || run_semantic_text(&query, device.as_deref())).await
}

#[cfg(test)]
mod tests {
    use super::*;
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
