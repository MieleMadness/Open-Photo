use super::*;

#[test]
#[ignore = "existing pinned bundle and generated RGB only; new report required"]
fn background_generation_cancels_loading_and_image_stages() {
    let root = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").expect("bundle"));
    let output =
        PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_GENERATION_OUTPUT").expect("new report"));
    let reference = PathBuf::from(
        std::env::var_os("OPENPHOTO_GEMMA_GENERATION_REFERENCE").expect("profile reference"),
    );
    let (load_fence, invalidate_load) = crate::ai_index::test_generation_fence();
    let mut reads = 0;
    let mut load_points = Vec::new();
    let error = GemmaSession::new_checked(&root, Some("cpu"), |point| {
        load_points.push(point);
        if point == Checkpoint::ArtifactRead {
            reads += 1;
            if reads == 3 {
                invalidate_load();
            }
        }
        load_fence.check()
    })
    .err()
    .unwrap();
    assert_eq!(error, "AI indexing generation cancelled");
    assert_eq!(reads, 3);
    assert!(!load_points.contains(&Checkpoint::LoadEnvironment));

    let (fence, invalidate) = crate::ai_index::test_generation_fence();
    let mut session = GemmaSession::new_checked(&root, Some("cpu"), |_| fence.check()).unwrap();
    let image = || {
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(64, 64, image::Rgb([255, 0, 0])))
    };
    let mut points = Vec::new();
    let error = crate::ai_inference::run_semantic_dynamic_checked(
        &mut session,
        image(),
        &|| fence.cancelled(),
        |point| {
            points.push(point);
            if point == Checkpoint::VisionFinished {
                invalidate();
            }
            fence.check()
        },
    )
    .err()
    .unwrap();
    assert_eq!(error, "AI indexing generation cancelled");
    assert!(!points.contains(&Checkpoint::ImageText));
    assert!(fence
        .commit(|| -> Result<(), String> { panic!("obsolete generation published") })
        .unwrap()
        .is_none());
    let error = crate::ai_inference::run_semantic_image_with_session_checked(
        &mut session,
        "unavailable root",
        "unavailable image",
        &|| fence.cancelled(),
        || fence.check(),
    )
    .err()
    .unwrap();
    assert_eq!(error, "AI indexing generation cancelled");

    let result = session.image(image()).unwrap();
    let baseline: serde_json::Value =
        serde_json::from_slice(&fs::read(reference).unwrap()).unwrap();
    assert_eq!(baseline["key"], session.model_key());
    let expected = baseline["cases"][0]["image"].as_array().unwrap();
    assert_eq!(result.len(), 512);
    assert_eq!(expected.len(), result.len());
    let max_delta = result
        .iter()
        .zip(expected)
        .map(|(a, b)| (f64::from(*a) - b.as_f64().unwrap()).abs())
        .fold(0f64, f64::max);
    assert!(max_delta < 1e-7);
    let report = serde_json::json!({
        "appVersion": env!("CARGO_PKG_VERSION"), "syntheticOnly": true,
        "dynamicFrameAdapter": true,
        "loadCheckpoints": format!("{load_points:?}"),
        "imageCheckpoints": format!("{points:?}"),
        "cancelledBeforeEnvironment": true, "imageTextSkipped": true,
        "obsoletePublicationRefused": true, "cancelledBeforeDecode": true,
        "sessionReused": true, "maximumReferenceDelta": max_delta,
        "dimensions": result.len(), "modelKey": session.model_key(),
        "activeGraphTermination": false
    });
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
