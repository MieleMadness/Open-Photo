//! Explicit ignored fixture exporter; compiled only in native test builds.
use super::*;
use std::path::{Path, PathBuf};

fn ordinary(path: &Path, max_bytes: u64) -> Vec<u8> {
    for ancestor in path.ancestors() {
        let metadata = fs::symlink_metadata(ancestor).unwrap();
        assert!(!metadata.file_type().is_symlink(), "linked input rejected");
    }
    let metadata = fs::metadata(path).unwrap();
    assert!(metadata.is_file() && metadata.len() <= max_bytes);
    let bytes = fs::read(path).unwrap();
    assert_eq!(bytes.len() as u64, metadata.len());
    bytes
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[test]
#[ignore = "explicit generated-fixture OpenCLIP export; requires prepared pinned models and new output"]
fn export_synthetic_openclip_vectors() {
    let directory = |key| PathBuf::from(std::env::var_os(key).expect(key));
    let root = directory("OPENPHOTO_EVAL_FIXTURES").canonicalize().unwrap();
    let models = directory("OPENPHOTO_EVAL_MODELS").canonicalize().unwrap();
    let output = directory("OPENPHOTO_EVAL_OUTPUT");
    let parent = output.parent().unwrap().canonicalize().unwrap();
    assert!(!parent.starts_with(&root) && !parent.starts_with(&models));
    assert!(!output.exists(), "output already exists");
    let source = ordinary(&root.join("corpus.json"), 16 * 1024);
    let corpus: serde_json::Value = serde_json::from_slice(&source).unwrap();
    let smoke_expected = serde_json::json!({"schema":1,"id":"synthetic-smoke-v1","items":[
        {"id":"cat","type":"text","text":"A cat sleeping on a sofa."},
        {"id":"dog","type":"text","text":"A dog playing in a park."},
        {"id":"red","type":"image","path":"red.png","sha256":"ca96adb50da6a5f6cbfe03c9c5eb8ad8f1a6c88f526b8a4b9d9d7d3b9ef90157"}],
        "queries":[{"id":"cat-query","text":"a sleeping cat","relevant":["cat"]},
        {"id":"dog-query","text":"a dog outdoors","relevant":["dog"]},
        {"id":"red-query","text":"a completely red square","relevant":["red"]}]});
    let expected = if corpus["id"] == "synthetic-images-v1" {
        serde_json::from_str(include_str!("image-corpus-v1.json")).unwrap()
    } else {
        smoke_expected
    };
    assert_eq!(
        corpus, expected,
        "only the exact generated corpus is allowed"
    );
    let mut snapshots = Vec::new();
    for item in corpus["items"].as_array().unwrap() {
        if item["type"] != "image" {
            continue;
        }
        let image_path = root.join(item["path"].as_str().unwrap());
        let image = ordinary(&image_path, 1024 * 1024);
        assert_eq!(digest(&image), item["sha256"].as_str().unwrap());
        let xmp_path = image_path.with_extension("xmp");
        let xmp = ordinary(&xmp_path, 1024);
        assert_eq!(xmp, b"synthetic unchanged XMP sentinel\n");
        snapshots.push((image_path, image));
        snapshots.push((xmp_path, xmp));
    }
    for name in [
        "semantic.onnx",
        "semantic-text.onnx",
        "semantic-tokenizer.json",
    ] {
        let metadata = fs::symlink_metadata(models.join(name)).unwrap();
        assert!(metadata.is_file() && !metadata.file_type().is_symlink());
    }
    configure_bundled_directory(models);
    validate_supported_clip_bundle().unwrap();
    let mut items = Vec::new();
    let mut queries = Vec::new();
    let started = std::time::Instant::now();
    let mut vision_session = crate::ai_inference::semantic_image_session(Some("cpu")).unwrap();
    for item in corpus["items"].as_array().unwrap() {
        let (values, source_sha) = if item["type"] == "text" {
            let text = item["text"].as_str().unwrap();
            (
                crate::ai_text::run_semantic_text(text, Some("cpu")).unwrap(),
                digest(text.as_bytes()),
            )
        } else {
            let image_path = root.join(item["path"].as_str().unwrap());
            let result = crate::ai_inference::run_semantic_image_with_session(
                &mut vision_session,
                &root.to_string_lossy(),
                &image_path.to_string_lossy(),
            )
            .unwrap();
            (result.values, item["sha256"].as_str().unwrap().to_string())
        };
        assert!(values.len() == 512 && values.iter().all(|v| v.is_finite()));
        items.push(serde_json::json!({"id":item["id"],"vector":values,"sourceSha256":source_sha}));
    }
    for query in corpus["queries"].as_array().unwrap() {
        let values =
            crate::ai_text::run_semantic_text(query["text"].as_str().unwrap(), Some("cpu"))
                .unwrap();
        assert!(values.len() == 512 && values.iter().all(|v| v.is_finite()));
        queries.push(serde_json::json!({"id":query["id"],"vector":values}));
    }
    validate_supported_clip_bundle().unwrap();
    assert_eq!(ordinary(&root.join("corpus.json"), 16 * 1024), source);
    for (path, before) in snapshots {
        assert_eq!(ordinary(&path, 1024 * 1024), before);
    }
    let report = serde_json::json!({"schema":1,"kind":"openclip-native-fixture-vectors","syntheticOnly":true,
        "corpus":corpus,"items":items,"queries":queries,"modelHashes":{
        "vision":SUPPORTED_CLIP_VISION_SHA256,"text":SUPPORTED_CLIP_TEXT_SHA256,"tokenizer":SUPPORTED_CLIP_TOKENIZER_SHA256},
        "runtime":{"package":"ort","version":"2.0.0-rc.15","provider":"cpu","telemetry":false},
        "preprocessing":"production OpenCLIP oriented image preprocessing and 77-token text policy",
        "measurement":{"milliseconds":started.elapsed().as_secs_f64()*1000.0,"includesSessionCreationAndVerification":true},
        "fixturesPreserved":true,"modelsReverified":true,"appVersion":env!("CARGO_PKG_VERSION")});
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .unwrap();
    file.write_all(&serde_json::to_vec_pretty(&report).unwrap())
        .unwrap();
    file.sync_all().unwrap();
}
