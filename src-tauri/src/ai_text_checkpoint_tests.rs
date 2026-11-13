use super::*;
use miele_photo_ai_native::Checkpoint;
use std::{fs, path::PathBuf};

#[test]
#[ignore = "existing pinned bundle; generated text only; new report required"]
fn foreground_query_cancels_loading_and_discards_completed_vector() {
    let bundle =
        PathBuf::from(std::env::var_os("OPENPHOTO_AI_BUNDLE_DIRECTORY").expect("staged bundle"));
    let output =
        PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_SEARCH_OUTPUT").expect("new report"));
    let reference = PathBuf::from(
        std::env::var_os("OPENPHOTO_GEMMA_SEARCH_REFERENCE").expect("profile reference"),
    );
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(bundle.canonicalize().unwrap()));
    crate::ai_models::configure_bundled_directory(bundle);
    let query = "a completely red square";
    let mut load_points = Vec::new();
    let error = run_semantic_text_checked(query, Some("cpu"), |point| {
        load_points.push(point);
        if point == Checkpoint::ArtifactRead {
            Err("cancel loading".into())
        } else {
            Ok(())
        }
    })
    .err()
    .unwrap();
    assert_eq!(error, "cancel loading");
    assert!(!load_points.contains(&Checkpoint::LoadEnvironment));
    let mut cancelled_points = Vec::new();
    let error = run_semantic_text_checked(query, Some("cpu"), |point| {
        cancelled_points.push(point);
        if point == Checkpoint::QueryFinished {
            Err("cancel completed query".into())
        } else {
            Ok(())
        }
    })
    .err()
    .unwrap();
    assert_eq!(error, "cancel completed query");
    let mut current_points = Vec::new();
    let result = run_semantic_text_checked(query, Some("cpu"), |point| {
        current_points.push(point);
        Ok(())
    })
    .unwrap();
    assert!(result.tokens > 0);
    assert_eq!(result.values.len(), 512);
    assert!(!cancelled_points.contains(&Checkpoint::LoadVision));
    assert!(!current_points.contains(&Checkpoint::LoadVision));
    let baseline: serde_json::Value =
        serde_json::from_slice(&fs::read(reference).unwrap()).unwrap();
    assert_eq!(baseline["key"], result.model_key);
    let expected = baseline["cases"][0]["query"].as_array().unwrap();
    assert_eq!(expected.len(), result.values.len());
    let max_delta = result
        .values
        .iter()
        .zip(expected)
        .map(|(a, b)| (f64::from(*a) - b.as_f64().unwrap()).abs())
        .fold(0f64, f64::max);
    assert!(max_delta < 1e-7);
    let report = serde_json::json!({"appVersion":env!("CARGO_PKG_VERSION"),"syntheticOnly":true,"activeGraphTermination":false,"cancelledBeforeEnvironment":true,"completedVectorDiscarded":true,"nextQueryPassed":true,"visionNotLoaded":true,"loadCheckpoints":format!("{load_points:?}"),"cancelledQueryCheckpoints":format!("{cancelled_points:?}"),"currentQueryCheckpoints":format!("{current_points:?}"),"maximumReferenceDelta":max_delta,"modelKey":result.model_key,"dimensions":result.values.len(),"tokens":result.tokens});
    use std::io::Write;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .unwrap();
    file.write_all(&serde_json::to_vec_pretty(&report).unwrap())
        .unwrap();
    file.sync_all().unwrap();
}
