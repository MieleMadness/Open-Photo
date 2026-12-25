//! Offline AI model storage. This module never sends data to a network service.
//! Semantic model slots require the complete pinned EmbeddingGemma 2 bundle.
use crate::image_decode::POLICY;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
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
pub(crate) const SUPPORTED_GEMMA_VISION_SHA256: &str =
    "bb0de2df53a2448a32dc7908a187c168c8afd514d4d6f674f7f46024875fa4e3";
pub(crate) const SUPPORTED_GEMMA_TEXT_SHA256: &str =
    "d06edd601f851c633a2519304cbeb8dc6170d7ceb61b436625c17fb9b6e74953";
pub(crate) const SUPPORTED_GEMMA_TOKENIZER_SHA256: &str =
    "4d777ef5bdc1aa36227abdfb77c3e49e7b9c892d16e1b6bda41c393504828be4";
pub(crate) const SUPPORTED_YUNET_SHA256: &str =
    "ebafce4e3c118d6554634be5c27ab333b4c047a9a8c3faf1d7cf93101c22f0f0";
pub(crate) const SUPPORTED_SFACE_SHA256: &str =
    "0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79";
pub(crate) const SUPPORTED_OCR_DETECTOR_SHA256: &str =
    "ea07c15d38ac40cd69da3c493444ec75b44ff23840553ff8ba102c1219ed39c2";
pub(crate) const SUPPORTED_OCR_RECOGNIZER_SHA256: &str =
    "e8770c967605983d1570cdf5352041dfb68fa0c21664f49f47b155abd3e0e318";

pub(crate) fn model_directory() -> Result<PathBuf, String> {
    let dir = dirs::data_local_dir()
        .ok_or("Local application data folder unavailable")?
        .join("Open-Photo")
        .join("ai-models");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}
pub(crate) fn model_name(kind: &str) -> Result<&'static str, String> {
    match kind {
        "semantic" => Ok("gemma2/onnx/vision_encoder_quantized.onnx"),
        "semantic_text" => Ok("gemma2/onnx/model_quantized.onnx"),
        "semantic_tokenizer" => Ok("gemma2/tokenizer.json"),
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
        "semantic" => Ok(SUPPORTED_GEMMA_VISION_SHA256),
        "semantic_text" => Ok(SUPPORTED_GEMMA_TEXT_SHA256),
        "semantic_tokenizer" => Ok(SUPPORTED_GEMMA_TOKENIZER_SHA256),
        "faces" => Ok(SUPPORTED_YUNET_SHA256),
        "face_embedder" => Ok(SUPPORTED_SFACE_SHA256),
        "ocr" => Ok(SUPPORTED_OCR_DETECTOR_SHA256),
        "ocr_recognizer" => Ok(SUPPORTED_OCR_RECOGNIZER_SHA256),
        _ => Err("Unknown model type".into()),
    }
}

fn fingerprint(path: &Path) -> Result<(u64, String), String> {
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut bytes = 0_u64;
    let mut block = [0_u8; 65536];
    loop {
        let read = file.read(&mut block).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        bytes += read as u64;
        if bytes > MAX_MODEL_BYTES {
            return Err("Model exceeds the 2 GB size limit".into());
        }
        hash.update(&block[..read]);
    }
    if bytes == 0 {
        return Err("Empty model file".into());
    }
    Ok((bytes, format!("{:x}", hash.finalize())))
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

pub(crate) fn gemma_bundle_directory() -> Result<PathBuf, String> {
    let bundled = bundled_directory().join("gemma2");
    if bundled.is_dir() {
        Ok(bundled)
    } else {
        Ok(model_directory()?.join("gemma2"))
    }
}
pub(crate) fn validate_semantic_bundle() -> Result<String, String> {
    crate::ai_gemma::verify_bundle(&gemma_bundle_directory()?)?;
    Ok(crate::ai_gemma::key())
}

pub(crate) fn ocr_recognizer_key() -> String {
    format!(
        "ppocrv4-en-rec-mobile:{POLICY}:ctc-v3:crop-v2:width-v1:{SUPPORTED_OCR_RECOGNIZER_SHA256}"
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
    Ok((
        format!("ppocrv3-en-det-mobile:{POLICY}:{detector}"),
        ocr_recognizer_key(),
    ))
}

pub(crate) fn face_detector_key() -> String {
    format!("yunet-2026may:{POLICY}:weak-recovery-v1:{SUPPORTED_YUNET_SHA256}")
}

/// Saved faces from the supported embedder carry this key. Reading them does not need the model file.
pub(crate) fn face_embedder_key() -> String {
    format!("sface-2021dec:{POLICY}:{SUPPORTED_SFACE_SHA256}")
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
    Ok((face_detector_key(), face_embedder_key()))
}

pub(crate) fn model_inventory() -> Result<Vec<ModelInfo>, String> {
    let gemma_ready = crate::ai_gemma::verify_bundle(&gemma_bundle_directory()?).is_ok();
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
        let compatible =
            sha.eq_ignore_ascii_case(expected) && (!kind.starts_with("semantic") || gemma_ready);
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
    if kind.starts_with("semantic") {
        return Err("Gemma search requires the complete verified bundled model set; repair or reinstall Open-Photo".into());
    }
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
            _ => "This slot only accepts the pinned bundled model asset".into(),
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
    if kind.starts_with("semantic") {
        // A kept query model protects its files.
        crate::ai_text::release_query_model();
    }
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
        assert_eq!(text.values.len(), 512);
        assert!(text.values.iter().all(|v| v.is_finite()));
        assert_eq!(text.model_key, crate::ai_gemma::key());
        assert_eq!(vision.model_key, text.model_key);
        crate::ai_faces::bundled_inference_acceptance().unwrap();
        crate::ai_ocr::bundled_inference_acceptance().unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), before);
        if let Some(output) = std::env::var_os("OPENPHOTO_AI_ACCEPTANCE_OUTPUT") {
            use std::io::Write;
            let report = serde_json::json!({"app_version":env!("CARGO_PKG_VERSION"),"models_verified":7,"provider":"cpu","semantic_image":true,"semantic_text":true,"face_detector":true,"face_embedder":true,"ocr_detector":true,"ocr_recognizer":true,"source_unchanged":true,"scope":"Synthetic inference with bundled assets; not accuracy or GPU acceptance"});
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
}
