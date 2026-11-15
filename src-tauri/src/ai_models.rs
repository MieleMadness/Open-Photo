//! Offline AI model storage. This module never sends data to a network service.
//! Semantic model slots are validated against one supported OpenCLIP bundle before execution.
use crate::image_decode::POLICY;
use serde::Serialize;
use std::{
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::OnceLock,
};
static BUNDLED_DIRECTORY: OnceLock<PathBuf> = OnceLock::new();
pub(crate) fn configure_bundled_directory(path: PathBuf) {
    let _ = BUNDLED_DIRECTORY.set(path);
}
fn bundled_directory() -> PathBuf {
    BUNDLED_DIRECTORY
        .get()
        .cloned()
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/ai-models"))
}

const MAX_MODEL_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub(crate) const CLIP_PREPROCESSING_REVISION: &str = "openphoto-openclip-oriented-v2-l2f64-v1";

pub(crate) fn semantic_embedding_space() -> Result<local_ai_contract::EmbeddingSpace, String> {
    local_ai_contract::EmbeddingSpace::from_model_pair(
        SUPPORTED_CLIP_TEXT_SHA256,
        SUPPORTED_CLIP_VISION_SHA256,
        SUPPORTED_CLIP_TOKENIZER_SHA256,
        CLIP_PREPROCESSING_REVISION,
        512,
    )
    .map_err(|error| error.to_string())
}
pub(crate) const SUPPORTED_CLIP_VISION_SHA256: &str =
    "7e14f76233d0c840c0621b1ef68f5877efe9357850782b1bbaf0c01693f73b43";
pub(crate) const SUPPORTED_CLIP_TEXT_SHA256: &str =
    "252b86e0ef1fc95b22cfd52fbf647142727fdbecc152556ffe0fba0b10a80370";
pub(crate) const SUPPORTED_CLIP_TOKENIZER_SHA256: &str =
    "b556ac8c99757ffb677208af34bc8c6721572114111a6e0aaf5fa69ff0b8d842";
pub(crate) const SUPPORTED_YUNET_SHA256: &str =
    "ebafce4e3c118d6554634be5c27ab333b4c047a9a8c3faf1d7cf93101c22f0f0";
pub(crate) const SUPPORTED_SFACE_SHA256: &str =
    "0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79";
pub(crate) const SUPPORTED_OCR_DETECTOR_SHA256: &str =
    "ea07c15d38ac40cd69da3c493444ec75b44ff23840553ff8ba102c1219ed39c2";
pub(crate) const SUPPORTED_OCR_RECOGNIZER_SHA256: &str =
    "e8770c967605983d1570cdf5352041dfb68fa0c21664f49f47b155abd3e0e318";

pub(crate) fn model_directory() -> Result<PathBuf, String> {
    let dir = crate::profile::data_directory()?.join("ai-models");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}
pub(crate) fn model_name(kind: &str) -> Result<&'static str, String> {
    match kind {
        "semantic" => Ok("semantic.onnx"),
        "semantic_text" => Ok("semantic-text.onnx"),
        "semantic_tokenizer" => Ok("semantic-tokenizer.json"),
        "faces" => Ok("faces-yunet.onnx"),
        "face_embedder" => Ok("faces-sface.onnx"),
        "ocr" => Ok("ocr-detector.onnx"),
        "ocr_recognizer" => Ok("ocr-recognizer.onnx"),
        _ => Err("Unknown model type".into()),
    }
}
#[derive(Serialize)]
pub struct ModelInfo {
    pub(crate) kind: String,
    pub(crate) installed: bool,
    pub(crate) bytes: u64,
    pub(crate) sha256: Option<String>,
    pub(crate) expected_sha256: String,
    pub(crate) compatible: bool,
}

pub(crate) fn supported_sha256(kind: &str) -> Result<&'static str, String> {
    match kind {
        "semantic" => Ok(SUPPORTED_CLIP_VISION_SHA256),
        "semantic_text" => Ok(SUPPORTED_CLIP_TEXT_SHA256),
        "semantic_tokenizer" => Ok(SUPPORTED_CLIP_TOKENIZER_SHA256),
        "faces" => Ok(SUPPORTED_YUNET_SHA256),
        "face_embedder" => Ok(SUPPORTED_SFACE_SHA256),
        "ocr" => Ok(SUPPORTED_OCR_DETECTOR_SHA256),
        "ocr_recognizer" => Ok(SUPPORTED_OCR_RECOGNIZER_SHA256),
        _ => Err("Unknown model type".into()),
    }
}

fn fingerprint(path: &Path) -> Result<(u64, String), String> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let observed = local_ai_contract::fingerprint_asset(file, MAX_MODEL_BYTES)
        .map_err(|error| error.to_string())?;
    Ok((observed.bytes, observed.sha256))
}

fn read_verified_asset(path: &Path, expected_sha256: &str) -> Result<Vec<u8>, String> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(1); // FILE_SHARE_READ: no writes/deletion during verification/copy.
    }
    let mut file = options.open(path).map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("AI assets must be regular files".into());
    }
    let observed = local_ai_contract::fingerprint_asset(&mut file, MAX_MODEL_BYTES)
        .map_err(|error| error.to_string())?;
    if observed.sha256 != expected_sha256 {
        return Err("AI asset failed approved checksum verification".into());
    }
    file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact((observed.bytes + 1) as usize)
        .map_err(|_| "Not enough memory to load the verified AI asset".to_string())?;
    file.take(observed.bytes + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let copied = local_ai_contract::fingerprint_asset(bytes.as_slice(), MAX_MODEL_BYTES)
        .map_err(|error| error.to_string())?;
    if copied.bytes != observed.bytes || copied.sha256 != expected_sha256 {
        return Err("AI asset changed during verified loading".into());
    }
    Ok(bytes)
}

pub(crate) fn verified_model_bytes(kind: &str) -> Result<Vec<u8>, String> {
    let expected = supported_sha256(kind)?;
    read_verified_asset(&installed_model_path(kind)?, expected)
}
fn model_candidate(kind: &str) -> Result<PathBuf, String> {
    let bundled = bundled_directory().join(model_name(kind)?);
    if bundled.is_file() {
        Ok(bundled)
    } else {
        Ok(model_directory()?.join(model_name(kind)?))
    }
}
pub(crate) fn installed_model_path(kind: &str) -> Result<PathBuf, String> {
    let path = model_candidate(kind)?;
    if !path.is_file() {
        return Err(format!("{kind} model is not installed"));
    }
    Ok(path)
}

pub(crate) fn installed_model_sha256(kind: &str) -> Result<String, String> {
    let path = installed_model_path(kind)?;
    fingerprint(&path).map(|(_, sha)| sha)
}

pub(crate) fn validate_supported_clip_bundle() -> Result<String, String> {
    let vision = installed_model_sha256("semantic")?;
    let text = installed_model_sha256("semantic_text")?;
    let tokenizer = installed_model_sha256("semantic_tokenizer")?;
    if vision != SUPPORTED_CLIP_VISION_SHA256
        || text != SUPPORTED_CLIP_TEXT_SHA256
        || tokenizer != SUPPORTED_CLIP_TOKENIZER_SHA256
    {
        return Err(
            "Semantic search requires the supported OpenCLIP ViT-B/32 vision model, text model, and tokenizer bundle"
                .into(),
        );
    }
    Ok(semantic_embedding_space()?.revision())
}

pub(crate) fn validate_supported_clip_vision() -> Result<String, String> {
    let vision = installed_model_sha256("semantic")?;
    if vision != SUPPORTED_CLIP_VISION_SHA256 {
        return Err(
            "Semantic image indexing requires the supported OpenCLIP ViT-B/32 vision model".into(),
        );
    }
    Ok(semantic_embedding_space()?.revision())
}

pub(crate) const OCR_POSTPROCESS_REVISION: &str = "dbrect-unclip1.5-empty-quarterturn8mp-v1";

pub(crate) fn ocr_bundle_keys(detector: &str, recognizer: &str) -> (String, String) {
    (
        format!("ppocrv3-en-det-mobile:{POLICY}:{OCR_POSTPROCESS_REVISION}:{detector}"),
        format!("ppocrv4-en-rec-mobile:{POLICY}:{OCR_POSTPROCESS_REVISION}:{recognizer}"),
    )
}

pub(crate) fn validate_supported_ocr_bundle() -> Result<(String, String), String> {
    let detector = installed_model_sha256("ocr")?;
    let recognizer = installed_model_sha256("ocr_recognizer")?;
    if detector != SUPPORTED_OCR_DETECTOR_SHA256 || recognizer != SUPPORTED_OCR_RECOGNIZER_SHA256 {
        return Err(
            "OCR indexing requires the supported PP-OCRv3 English detector and PP-OCRv4 English recognizer"
                .into(),
        );
    }
    Ok(ocr_bundle_keys(&detector, &recognizer))
}

pub(crate) fn validate_supported_face_bundle() -> Result<(String, String), String> {
    let detector = installed_model_sha256("faces")?;
    let embedder = installed_model_sha256("face_embedder")?;
    if detector != SUPPORTED_YUNET_SHA256 || embedder != SUPPORTED_SFACE_SHA256 {
        return Err(
            "People indexing requires the supported YuNet 2026may detector and SFace 2021dec embedding model"
                .into(),
        );
    }
    Ok((
        format!("yunet-2026may:{POLICY}:{detector}"),
        format!("sface-2021dec:{POLICY}:{embedder}"),
    ))
}

pub(crate) fn model_inventory() -> Result<Vec<ModelInfo>, String> {
    [
        "semantic",
        "semantic_text",
        "semantic_tokenizer",
        "faces",
        "face_embedder",
        "ocr",
        "ocr_recognizer",
    ]
    .iter()
    .map(|kind| {
        let file = model_candidate(kind)?;
        if !file.is_file() {
            return Ok(ModelInfo {
                kind: (*kind).into(),
                installed: false,
                bytes: 0,
                sha256: None,
                expected_sha256: supported_sha256(kind)?.into(),
                compatible: false,
            });
        }
        let (bytes, sha) = fingerprint(&file)?;
        let expected = supported_sha256(kind)?;
        let compatible = sha.eq_ignore_ascii_case(expected);
        Ok(ModelInfo {
            kind: (*kind).into(),
            installed: true,
            bytes,
            sha256: Some(sha),
            expected_sha256: expected.into(),
            compatible,
        })
    })
    .collect()
}
#[tauri::command]
pub async fn ai_model_status() -> Result<Vec<ModelInfo>, String> {
    tauri::async_runtime::spawn_blocking(model_inventory)
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub fn ai_import_model(
    kind: String,
    path: String,
    expected_sha256: String,
) -> Result<ModelInfo, String> {
    let name = model_name(&kind)?;
    if expected_sha256.len() != 64 || !expected_sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("A 64-character SHA-256 checksum is required to verify a model".into());
    }
    let source = fs::canonicalize(&path).map_err(|e| e.to_string())?;
    let expected_extension = if kind == "semantic_tokenizer" {
        "json"
    } else {
        "onnx"
    };
    if !source.is_file()
        || source
            .extension()
            .and_then(|v| v.to_str())
            .is_none_or(|v| !v.eq_ignore_ascii_case(expected_extension))
    {
        return Err(format!(
            "Choose a valid local .{expected_extension} file for this AI slot"
        ));
    }
    let (size, sha) = fingerprint(&source)?;
    let supported_sha = supported_sha256(&kind)?;
    if sha != supported_sha {
        return Err(match kind.as_str() {
            "faces" => "The People detector slot only accepts YuNet 2026may from OpenCV Zoo".into(),
            "face_embedder" => {
                "The People embedding slot only accepts SFace 2021dec from OpenCV Zoo".into()
            }
            "ocr" => {
                "The OCR detector slot only accepts the pinned PP-OCRv3 English mobile detector"
                    .into()
            }
            "ocr_recognizer" => {
                "The OCR recognizer slot only accepts the pinned PP-OCRv4 English mobile recognizer"
                    .into()
            }
            _ => "This semantic slot only accepts the supported OpenCLIP ViT-B/32 bundle asset"
                .into(),
        });
    }
    if !sha.eq_ignore_ascii_case(&expected_sha256) {
        return Err("Model checksum mismatch: nothing was installed".into());
    }
    let dir = model_directory()?;
    let destination = dir.join(name);
    if destination.exists() {
        return Err(
            "This model slot is already installed; existing models are never overwritten".into(),
        );
    }
    let mut source_file = fs::File::open(source).map_err(|e| e.to_string())?;
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&destination)
        .map_err(|e| e.to_string())?;
    let copied = std::io::copy(&mut source_file, &mut output).map_err(|e| e.to_string());
    let synced = output.flush().and_then(|_| output.sync_all());
    drop(output);
    if copied.as_ref().is_err() || synced.is_err() {
        let _ = fs::remove_file(destination);
        return Err("Unable to install model".into());
    }
    let (written, digest) = fingerprint(&destination)?;
    if written != size || digest != sha {
        let _ = fs::remove_file(destination);
        return Err("Installed model verification failed".into());
    }
    Ok(ModelInfo {
        kind,
        installed: true,
        bytes: written,
        compatible: digest.eq_ignore_ascii_case(supported_sha),
        sha256: Some(digest),
        expected_sha256: supported_sha.into(),
    })
}
/// Remove only a known model slot under the private application-data folder.
/// Never touches user photos or arbitrary input paths.
#[tauri::command]
pub fn ai_remove_model(kind: String) -> Result<bool, String> {
    let name = model_name(&kind)?;
    let destination = model_directory()?.join(name);
    match fs::remove_file(&destination) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.to_string()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn installer_manifest_matches_every_supported_model_contract() {
        let manifest: serde_json::Value =
            serde_json::from_str(include_str!("../../config/ai-models.json")).unwrap();
        let models = manifest["models"].as_array().unwrap();
        assert_eq!(models.len(), 7);
        let mut kinds = std::collections::BTreeSet::new();
        for model in models {
            let kind = model["kind"].as_str().unwrap();
            assert!(kinds.insert(kind));
            assert_eq!(model["name"], model_name(kind).unwrap());
            assert_eq!(model["sha256"], supported_sha256(kind).unwrap());
            assert!(model["url"].as_str().unwrap().starts_with("https://"));
        }
    }
    #[test]
    #[ignore = "bundled CPU inference acceptance; run explicitly with installed or prepared AI assets"]
    fn bundled_ai_models_acceptance() {
        if let Some(directory) = std::env::var_os("OPENPHOTO_AI_BUNDLE_DIRECTORY") {
            configure_bundled_directory(directory.into());
        }
        let models = model_inventory().unwrap();
        assert_eq!(models.len(), 7);
        assert!(models.iter().all(|m| m.compatible));
        let root =
            std::env::temp_dir().join(format!("openphoto-ai-{}", crate::video_project::id()));
        std::fs::create_dir(&root).unwrap();
        let file = root.join("synthetic.png");
        image::RgbImage::from_fn(320, 192, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 120])
        })
        .save(&file)
        .unwrap();
        let before = std::fs::read(&file).unwrap();
        let vision = crate::ai_inference::run_semantic_image(
            root.to_string_lossy().into(),
            file.to_string_lossy().into(),
            Some("cpu".into()),
        )
        .unwrap();
        assert_eq!(vision.values.len(), 512);
        assert!(vision.values.iter().all(|v| v.is_finite()));
        let text = crate::ai_text::run_semantic_text("a red photograph", Some("cpu")).unwrap();
        assert_eq!(text.len(), 512);
        assert!(text.iter().all(|v| v.is_finite()));
        let preprocessing_revision = CLIP_PREPROCESSING_REVISION;
        let space = semantic_embedding_space().unwrap();
        assert_eq!(validate_supported_clip_bundle().unwrap(), space.revision());
        assert_eq!(validate_supported_clip_vision().unwrap(), space.revision());
        let image_vector: Vec<f64> = vision
            .values
            .iter()
            .map(|value| f64::from(*value))
            .collect();
        let text_vector: Vec<f64> = text.iter().map(|value| f64::from(*value)).collect();
        for vector in [&image_vector, &text_vector] {
            let norm = vector.iter().map(|value| value * value).sum::<f64>().sqrt();
            assert!((norm - 1.0).abs() < 1e-5);
        }
        let cross_modal_similarity = space
            .similarity(&text_vector, &space, &image_vector)
            .unwrap();
        assert!(cross_modal_similarity.is_finite());
        assert!((-1.0..=1.0).contains(&cross_modal_similarity));
        let production_ranking_score = crate::ai_embeddings::score_current_embeddings(
            &space,
            &space.revision(),
            &text,
            &vision.values,
        )
        .unwrap();
        assert!((f64::from(production_ranking_score) - cross_modal_similarity).abs() < 1e-6);
        let repeated_text =
            crate::ai_text::run_semantic_text("a red photograph", Some("cpu")).unwrap();
        let repeated_vector: Vec<f64> = repeated_text
            .iter()
            .map(|value| f64::from(*value))
            .collect();
        let repeat_similarity = space
            .similarity(&text_vector, &space, &repeated_vector)
            .unwrap();
        assert!(repeat_similarity > 0.999);
        crate::ai_faces::bundled_inference_acceptance().unwrap();
        crate::ai_ocr::bundled_inference_acceptance().unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), before);
        if let Some(output) = std::env::var_os("OPENPHOTO_AI_ACCEPTANCE_OUTPUT") {
            use std::io::Write;
            let report = serde_json::json!({"app_version":env!("CARGO_PKG_VERSION"),"debug_assertions":cfg!(debug_assertions),"models_verified":7,"provider":"cpu","semantic_image":true,"semantic_text":true,"face_detector":true,"face_embedder":true,"ocr_detector":true,"ocr_recognizer":true,"source_unchanged":true,"shared_model_pair_identity":true,"production_ranking_score":production_ranking_score,"cache_revision":space.revision(),"preprocessing_revision":preprocessing_revision,"text_sha256":SUPPORTED_CLIP_TEXT_SHA256,"vision_sha256":SUPPORTED_CLIP_VISION_SHA256,"tokenizer_sha256":SUPPORTED_CLIP_TOKENIZER_SHA256,"normalized_outputs":true,"cross_modal_similarity":cross_modal_similarity,"repeat_text_similarity":repeat_similarity,"scope":"Synthetic inference with bundled assets; not accuracy, GPU or cross-app equivalence acceptance"});
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(output)
                .unwrap();
            f.write_all(&serde_json::to_vec_pretty(&report).unwrap())
                .unwrap();
        }
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    #[ignore = "explicit generated-input face/OCR execution recovery with cached public assets"]
    fn face_ocr_recovery_acceptance() {
        use std::io::Write;
        let directory = std::path::PathBuf::from(
            std::env::var_os("OPENPHOTO_AI_BUNDLE_DIRECTORY")
                .expect("Supply cached public model directory"),
        );
        for kind in ["faces", "face_embedder", "ocr", "ocr_recognizer"] {
            assert!(directory.join(model_name(kind).unwrap()).is_file());
        }
        configure_bundled_directory(directory);
        let output = std::path::PathBuf::from(
            std::env::var_os("OPENPHOTO_AI_FACE_OCR_OUTPUT")
                .expect("Supply a new evidence directory"),
        );
        std::fs::create_dir(&output).unwrap();
        let report = serde_json::json!({"app_version":env!("CARGO_PKG_VERSION"),"debug_assertions":cfg!(debug_assertions),"faces":crate::ai_faces::bundled_recovery_acceptance().unwrap(),"ocr":crate::ai_ocr::bundled_recovery_acceptance().unwrap(),"scope":"Test-only typed runtime faults with generated pixels and real CPU recovery; no private library, real device-loss test or face/OCR GPU profile"});
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output.join("acceptance.json"))
            .unwrap();
        file.write_all(&serde_json::to_vec_pretty(&report).unwrap())
            .unwrap();
    }

    #[test]
    #[ignore = "explicit generated-input face/OCR CPU/automatic provider diagnostics"]
    fn face_ocr_provider_diagnostics() {
        use std::io::Write;
        let directory = std::path::PathBuf::from(
            std::env::var_os("OPENPHOTO_AI_BUNDLE_DIRECTORY")
                .expect("Supply public model directory"),
        );
        for kind in ["faces", "face_embedder", "ocr", "ocr_recognizer"] {
            assert!(directory.join(model_name(kind).unwrap()).is_file());
        }
        configure_bundled_directory(directory);
        let output = std::path::PathBuf::from(
            std::env::var_os("OPENPHOTO_AI_FACE_OCR_PROVIDER_OUTPUT")
                .expect("Supply new output directory"),
        );
        std::fs::create_dir(&output).unwrap();
        let report = serde_json::json!({"app_version":env!("CARGO_PKG_VERSION"),"debug_assertions":cfg!(debug_assertions),"faces":crate::ai_faces::bundled_provider_diagnostics(&output),"ocr":crate::ai_ocr::bundled_provider_diagnostics(&output),"scope":"Generated pixels; recovery disabled; auto failures are diagnostic outcomes, not hidden CPU recoveries; no accuracy, utilization or device-loss claim"});
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output.join("diagnostics.json"))
            .unwrap();
        file.write_all(&serde_json::to_vec_pretty(&report).unwrap())
            .unwrap();
        for (pipeline, stages) in [
            ("faces", ["detector", "embedder"]),
            ("ocr", ["detector", "recognizer"]),
        ] {
            for stage in stages {
                assert_eq!(
                    report[pipeline]["cpu"][stage]["success"], true,
                    "CPU reference must run"
                );
                let providers = report[pipeline]["cpu"][stage]["executed_node_providers"]
                    .as_object()
                    .unwrap();
                assert_eq!(providers.len(), 1);
                assert!(providers.contains_key("CPUExecutionProvider"));
            }
        }
    }

    #[test]
    #[ignore = "explicit generated-input face/OCR raw CPU/automatic numerical comparison"]
    fn face_ocr_numerical_diagnostics() {
        use std::io::Write;
        let directory = std::path::PathBuf::from(
            std::env::var_os("OPENPHOTO_AI_BUNDLE_DIRECTORY")
                .expect("Supply public model directory"),
        );
        for kind in ["faces", "face_embedder", "ocr", "ocr_recognizer"] {
            assert!(directory.join(model_name(kind).unwrap()).is_file());
        }
        configure_bundled_directory(directory);
        let output = std::path::PathBuf::from(
            std::env::var_os("OPENPHOTO_AI_FACE_OCR_NUMERICAL_OUTPUT")
                .expect("Supply new output directory"),
        );
        std::fs::create_dir(&output).unwrap();
        let report = serde_json::json!({"app_version":env!("CARGO_PKG_VERSION"),"debug_assertions":cfg!(debug_assertions),"faces":crate::ai_faces::bundled_numerical_diagnostics(&output).unwrap(),"ocr":crate::ai_ocr::bundled_numerical_diagnostics(&output).unwrap(),"scope":"Generated inputs; raw output consistency before thresholds; no accuracy or general cross-device equivalence claim"});
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output.join("diagnostics.json"))
            .unwrap();
        file.write_all(&serde_json::to_vec_pretty(&report).unwrap())
            .unwrap();
        for (pipeline, stages) in [
            ("faces", ["detector", "embedder"]),
            ("ocr", ["detector", "recognizer"]),
        ] {
            for stage in stages {
                assert_eq!(
                    report[pipeline][stage]["comparison"]["within_tolerance"], true,
                    "{pipeline}/{stage} numerical comparison failed; inspect saved diagnostics"
                );
            }
        }
    }

    #[test]
    #[ignore = "explicit generated positive OCR fixture acceptance"]
    fn positive_ocr_acceptance() {
        use std::io::Write;
        let directory = std::path::PathBuf::from(
            std::env::var_os("OPENPHOTO_AI_BUNDLE_DIRECTORY").expect("Supply public models"),
        );
        for kind in ["ocr", "ocr_recognizer"] {
            assert!(directory.join(model_name(kind).unwrap()).is_file());
        }
        configure_bundled_directory(directory);
        let fixture = std::path::PathBuf::from(
            std::env::var_os("OPENPHOTO_OCR_POSITIVE_FIXTURE_DIRECTORY")
                .expect("Supply generated fixture directory"),
        );
        let manifest: serde_json::Value =
            serde_json::from_slice(&std::fs::read(fixture.join("fixture.json")).unwrap()).unwrap();
        assert_eq!(manifest["generator"], "create-ocr-fixture-v1");
        assert_eq!(manifest["expected"], "EXIT123");
        let path = fixture.join("synthetic-exit-123.png");
        let before = fingerprint(&path).unwrap();
        assert_eq!(manifest["sha256"], before.1);
        let output = std::path::PathBuf::from(
            std::env::var_os("OPENPHOTO_OCR_POSITIVE_OUTPUT")
                .expect("Supply new evidence directory"),
        );
        std::fs::create_dir(&output).unwrap();
        let report = serde_json::json!({"app_version":env!("CARGO_PKG_VERSION"),"debug_assertions":cfg!(debug_assertions),"fixture_sha256":before.1,"expected":"EXIT123","runs":crate::ai_ocr::positive_fixture_diagnostics(&fixture).unwrap(),"scope":"Generated single-line OCR smoke; not general accuracy or provider attribution"});
        assert_eq!(fingerprint(&path).unwrap(), before);
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output.join("diagnostics.json"))
            .unwrap();
        file.write_all(&serde_json::to_vec_pretty(&report).unwrap())
            .unwrap();
        for device in ["cpu", "auto"] {
            assert_eq!(
                report["runs"][device]["matches_expected"], true,
                "Positive {device} OCR failed; inspect saved diagnostics"
            );
        }
    }

    #[test]
    #[ignore = "explicit generated OCR multi-line and image-edge layout acceptance"]
    fn ocr_layout_acceptance() {
        use std::io::Write;
        let directory = std::path::PathBuf::from(
            std::env::var_os("OPENPHOTO_AI_BUNDLE_DIRECTORY").expect("Supply cached public models"),
        );
        for kind in ["ocr", "ocr_recognizer"] {
            assert!(directory.join(model_name(kind).unwrap()).is_file());
        }
        configure_bundled_directory(directory);
        let fixture = std::path::PathBuf::from(
            std::env::var_os("OPENPHOTO_OCR_LAYOUT_FIXTURES")
                .expect("Supply generated layout fixtures"),
        );
        let manifest: serde_json::Value =
            serde_json::from_slice(&std::fs::read(fixture.join("fixtures.json")).unwrap()).unwrap();
        let crowded = manifest["generator"] == "create-ocr-layout-fixtures-v2-crowded";
        assert!(crowded || manifest["generator"] == "create-ocr-layout-fixtures-v1");
        let output = std::path::PathBuf::from(
            std::env::var_os("OPENPHOTO_OCR_LAYOUT_OUTPUT").expect("Supply new evidence directory"),
        );
        std::fs::create_dir(&output).unwrap();
        let mut cases = Vec::new();
        for case in manifest["cases"].as_array().unwrap() {
            let name = case["file"].as_str().unwrap();
            assert!(if crowded {
                matches!(name, "close-lines.png" | "close-columns.png")
            } else {
                matches!(
                    name,
                    "two-lines.png" | "left-top-edge.png" | "right-edge.png"
                )
            });
            let path = fixture.join(name);
            let before = fingerprint(&path).unwrap();
            assert_eq!(case["sha256"], before.1);
            let runs = crate::ai_ocr::layout_fixture_diagnostics(
                &fixture,
                name,
                case["expected"].as_str().unwrap(),
                case["width"].as_u64().unwrap() as u32,
                case["height"].as_u64().unwrap() as u32,
            )
            .unwrap();
            assert_eq!(fingerprint(&path).unwrap(), before);
            cases.push(serde_json::json!({"fixture":case,"runs":runs}));
        }
        assert_eq!(cases.len(), if crowded { 2 } else { 3 });
        let report = serde_json::json!({"app_version":env!("CARGO_PKG_VERSION"),"debug_assertions":cfg!(debug_assertions),"cases":cases,"scope":"Generated layouts with source hashes and bounded regions; not broad accuracy, real photos or GPU attribution"});
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output.join("diagnostics.json"))
            .unwrap();
        file.write_all(&serde_json::to_vec_pretty(&report).unwrap())
            .unwrap();
        for case in report["cases"].as_array().unwrap() {
            for device in ["cpu", "auto"] {
                assert_eq!(
                    case["runs"][device]["matches_expected"], true,
                    "OCR layout text mismatch; inspect saved diagnostics"
                );
                assert_eq!(case["runs"][device]["bounded"], true);
            }
        }
    }

    #[test]
    #[ignore = "explicit generated OCR rotation diagnostics; upright control must pass"]
    fn ocr_rotation_diagnostics() {
        use std::io::Write;
        let directory = std::path::PathBuf::from(
            std::env::var_os("OPENPHOTO_AI_BUNDLE_DIRECTORY").expect("Supply public models"),
        );
        for kind in ["ocr", "ocr_recognizer"] {
            assert!(directory.join(model_name(kind).unwrap()).is_file());
        }
        configure_bundled_directory(directory);
        let fixture = std::path::PathBuf::from(
            std::env::var_os("OPENPHOTO_OCR_ROTATION_FIXTURES")
                .expect("Supply generated rotation fixtures"),
        );
        let manifest: serde_json::Value =
            serde_json::from_slice(&std::fs::read(fixture.join("fixtures.json")).unwrap()).unwrap();
        let quarterturn = manifest["generator"] == "create-ocr-layout-fixtures-v4-quarterturn";
        assert!(quarterturn || manifest["generator"] == "create-ocr-layout-fixtures-v3-rotated");
        let output = std::path::PathBuf::from(
            std::env::var_os("OPENPHOTO_OCR_ROTATION_OUTPUT")
                .expect("Supply new evidence directory"),
        );
        std::fs::create_dir(&output).unwrap();
        let mut cases = Vec::new();
        for case in manifest["cases"].as_array().unwrap() {
            let name = case["file"].as_str().unwrap();
            assert!(matches!(
                name,
                "upright.png"
                    | "tilt-minus5.png"
                    | "tilt-plus5.png"
                    | "quarter-turn.png"
                    | "quarter-turn-left.png"
            ));
            assert_eq!(case["expected"], "EXIT123");
            let path = fixture.join(name);
            let before = fingerprint(&path).unwrap();
            assert_eq!(case["sha256"], before.1);
            let runs = crate::ai_ocr::layout_fixture_diagnostics(
                &fixture,
                name,
                "EXIT123",
                case["width"].as_u64().unwrap() as u32,
                case["height"].as_u64().unwrap() as u32,
            )
            .unwrap();
            assert_eq!(fingerprint(&path).unwrap(), before);
            cases.push(serde_json::json!({"fixture":case,"runs":runs}));
        }
        assert_eq!(cases.len(), if quarterturn { 5 } else { 4 });
        let report = serde_json::json!({"app_version":env!("CARGO_PKG_VERSION"),"debug_assertions":cfg!(debug_assertions),"cases":cases,"scope":"Generated rotated pixels without orientation metadata; v4 requires all five fixtures to match; v3 preserves historical diagnostic semantics"});
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output.join("diagnostics.json"))
            .unwrap();
        file.write_all(&serde_json::to_vec_pretty(&report).unwrap())
            .unwrap();
        for case in report["cases"].as_array().unwrap() {
            for device in ["cpu", "auto"] {
                assert_eq!(case["runs"][device]["bounded"], true);
                if quarterturn || case["fixture"]["rotation"] == 0 {
                    assert_eq!(
                        case["runs"][device]["matches_expected"], true,
                        "Required rotation acceptance failed"
                    );
                }
            }
        }
    }

    #[test]
    fn invalid_model_type_is_rejected() {
        assert!(model_name("../escape").is_err());
        assert!(supported_sha256("../escape").is_err());
    }

    #[test]
    fn every_known_slot_has_a_pinned_sha256() {
        for kind in [
            "semantic",
            "semantic_text",
            "semantic_tokenizer",
            "faces",
            "face_embedder",
            "ocr",
            "ocr_recognizer",
        ] {
            let sha = supported_sha256(kind).unwrap();
            assert_eq!(sha.len(), 64);
            assert!(sha.bytes().all(|byte| byte.is_ascii_hexdigit()));
        }
    }
    #[test]
    fn empty_model_is_rejected() {
        let path = std::env::temp_dir().join(format!(
            "openphoto-test-empty-model-{}.onnx",
            std::process::id()
        ));
        fs::write(&path, []).unwrap();
        assert!(fingerprint(&path).is_err());
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn verified_asset_copy_survives_later_path_changes_and_rejects_corruption() {
        let path = std::env::temp_dir().join(format!(
            "openphoto-verified-{}.onnx",
            crate::video_project::id()
        ));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        file.write_all(b"abc").unwrap();
        drop(file);
        let digest = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let bytes = read_verified_asset(&path, digest).unwrap();
        fs::write(&path, b"xyz").unwrap();
        assert_eq!(bytes, b"abc");
        assert!(read_verified_asset(&path, digest).is_err());
        fs::write(&path, []).unwrap();
        assert!(read_verified_asset(&path, digest).is_err());
        fs::remove_file(path).unwrap();
    }
}
