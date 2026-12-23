//! Open Photo policy adapter over the shared native Gemma backend.
#[cfg(test)]
#[path = "ai_gemma_generation_tests.rs"]
mod generation_tests;
#[cfg(all(test, target_os = "windows"))]
#[path = "ai_gemma_lifetime_tests.rs"]
mod lifetime_tests;
#[cfg(test)]
#[path = "ai_gemma_profile_tests.rs"]
mod profile_tests;
#[cfg(test)]
use miele_photo_ai_core::normalize_embedding as normalized;
pub(crate) use miele_photo_ai_core::{validate_query, MODEL_KEY as KEY};
#[cfg(test)]
use miele_photo_ai_native::pinned_manifest as manifest;
pub(crate) use miele_photo_ai_native::verify_bundle;
use miele_photo_ai_native::Checkpoint;
#[cfg(test)]
use sha2::{Digest, Sha256};
use std::path::Path;
#[cfg(test)]
use std::{fs, path::PathBuf};
pub(crate) fn key() -> String {
    format!("{KEY}:{}", crate::image_decode::POLICY)
}
#[cfg(test)]
fn patches(image: image::DynamicImage) -> Result<(Vec<f32>, Vec<i64>, usize), String> {
    let rgb = image.to_rgb8();
    let input = miele_photo_ai_core::prepare_rgb(rgb.width(), rgb.height(), rgb.as_raw())?;
    Ok((
        input.pixel_values,
        input.pixel_position_ids,
        input.soft_tokens,
    ))
}
pub(crate) struct GemmaSession {
    inner: miele_photo_ai_native::Session,
}
impl GemmaSession {
    pub(crate) fn model_key(&self) -> String {
        key()
    }
    pub(crate) fn new(root: &Path, device: Option<&str>) -> Result<Self, String> {
        Self::load_with_threads(root, device, true, 1)
    }
    #[cfg(test)]
    pub(crate) fn new_query(root: &Path, device: Option<&str>) -> Result<Self, String> {
        Self::load_with_threads(root, device, false, 1)
    }
    pub(crate) fn new_query_checked(
        root: &Path,
        device: Option<&str>,
        check: impl FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<Self, String> {
        Self::load_checked(root, device, false, 1, check)
    }
    pub(crate) fn new_checked(
        root: &Path,
        device: Option<&str>,
        check: impl FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<Self, String> {
        Self::load_checked(root, device, true, 1, check)
    }
    fn load_with_threads(
        root: &Path,
        device: Option<&str>,
        with_vision: bool,
        threads: usize,
    ) -> Result<Self, String> {
        Self::load_checked(root, device, with_vision, threads, |_| Ok(()))
    }
    fn session_options(
        device: Option<&str>,
        with_vision: bool,
        threads: usize,
    ) -> Result<miele_photo_ai_native::SessionOptions, String> {
        let options = miele_photo_ai_native::SessionOptions::new(with_vision, threads)?;
        crate::ai_runtime::normalized_device(device)?;
        Ok(options)
    }

    fn load_checked(
        root: &Path,
        device: Option<&str>,
        with_vision: bool,
        threads: usize,
        check: impl FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<Self, String> {
        let options = Self::session_options(device, with_vision, threads)?;
        Ok(Self {
            inner: miele_photo_ai_native::Session::load_checked(
                root,
                options,
                crate::ai_runtime::environment,
                check,
            )?,
        })
    }
    #[cfg(test)]
    pub(crate) fn query(&mut self, text: &str) -> Result<Vec<f32>, String> {
        self.inner.query(text)
    }
    pub(crate) fn query_checked(
        &mut self,
        text: &str,
        check: impl FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<Vec<f32>, String> {
        self.inner.query_checked(text, check)
    }
    pub(crate) fn query_token_count(&self, text: &str) -> Result<usize, String> {
        self.inner.query_token_count(text)
    }
    pub(crate) fn image(&mut self, image: image::DynamicImage) -> Result<Vec<f32>, String> {
        self.image_checked(image, |_| Ok(()))
    }
    pub(crate) fn image_checked(
        &mut self,
        image: image::DynamicImage,
        mut check: impl FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<Vec<f32>, String> {
        check(Checkpoint::PrepareImage)?;
        // Consume an owned RGB buffer instead of copying a full camera frame.
        let rgb = image.into_rgb8();
        self.inner
            .image_rgb_checked(rgb.width(), rgb.height(), rgb.as_raw(), check)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires the pinned local bundle; generated RGB only"]
    fn shared_native_checkpoint_cancellation_preserves_session_reuse() {
        use miele_photo_ai_native::Checkpoint;
        let root = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").expect("bundle"));
        let output = PathBuf::from(
            std::env::var_os("OPENPHOTO_GEMMA_CHECKPOINT_OUTPUT").expect("new report"),
        );
        let mut session = GemmaSession::new(&root, Some("cpu")).unwrap();
        let rgb = [255, 0, 0].repeat(64 * 64);
        let mut image_points = Vec::new();
        let error = session
            .inner
            .image_rgb_checked(64, 64, &rgb, |point| {
                image_points.push(point);
                if point == Checkpoint::VisionFinished {
                    Err("synthetic image cancellation".into())
                } else {
                    Ok(())
                }
            })
            .unwrap_err();
        assert_eq!(error, "synthetic image cancellation");
        assert!(!image_points.contains(&Checkpoint::ImageText));
        let mut query_points = Vec::new();
        let error = session
            .inner
            .query_checked("red square", |point| {
                query_points.push(point);
                if point == Checkpoint::QueryFinished {
                    Err("synthetic query cancellation".into())
                } else {
                    Ok(())
                }
            })
            .unwrap_err();
        assert_eq!(error, "synthetic query cancellation");
        let image = session.inner.image_rgb(64, 64, &rgb).unwrap();
        let query = session.query("red square").unwrap();
        for vector in [&image, &query] {
            assert_eq!(vector.len(), 512);
            let norm = vector
                .iter()
                .map(|v| f64::from(*v).powi(2))
                .sum::<f64>()
                .sqrt();
            assert!((norm - 1.).abs() < 1e-5);
        }
        let report = serde_json::json!({
            "syntheticOnly": true, "activeGraphTermination": false,
            "imageCheckpoints": format!("{image_points:?}"),
            "queryCheckpoints": format!("{query_points:?}"),
            "imageTextSkipped": true, "sessionReused": true,
            "dimensions": image.len(), "modelKey": session.model_key()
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
    #[test]
    fn query_bounds_and_invalid_bundles_fail_without_changing_inputs() {
        assert_eq!(validate_query("  red photo  ").unwrap(), "red photo");
        assert!(validate_query(" ").is_err());
        assert!(validate_query(&"é".repeat(500)).is_ok());
        assert!(validate_query(&"x".repeat(501)).is_err());
        let root = std::env::temp_dir().join(format!(
            "openphoto-gemma-bundle-{}",
            crate::video_project::id()
        ));
        fs::create_dir(&root).unwrap();
        let path = root.join("unexpected.bin");
        fs::write(&path, b"preserved").unwrap();
        assert!(verify_bundle(&root).unwrap_err().contains("Unlisted"));
        assert_eq!(fs::read(&path).unwrap(), b"preserved");
        fs::remove_file(&path).unwrap();
        let path = root.join("config.json");
        fs::write(&path, b"invalid").unwrap();
        assert!(verify_bundle(&root).unwrap_err().contains("size mismatch"));
        assert_eq!(fs::read(&path).unwrap(), b"invalid");
        fs::remove_file(&path).unwrap();
        fs::remove_dir(root).unwrap();
        assert_ne!(key(), "openclip-vit-b32-oriented-v2");
        assert!(key().contains(crate::image_decode::POLICY));
    }
    #[test]
    fn preprocessing_uses_bounded_rgb_patches_and_positions() {
        let image = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            64,
            64,
            image::Rgb([255, 0, 0]),
        ));
        let (pixels, positions, tokens) = patches(image).unwrap();
        assert_eq!(pixels.len(), 2520 * 768);
        assert_eq!(positions.len(), 5040);
        assert_eq!(tokens, 256);
        assert_eq!(&pixels[..3], &[1., 0., 0.]);
        assert_eq!(&positions[..4], &[0, 0, 1, 0]);
        assert_eq!(positions[2304 * 2], -1);
        let pixel_bytes: Vec<u8> = pixels.iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(
            format!("{:x}", Sha256::digest(pixel_bytes)),
            "9d1b1dce9dcf65865949ae45b6617f62ad88b74abb1662e18dfc5d8910f6fe21"
        );
        let (_, _, tokens) = patches(image::DynamicImage::new_rgb8(1, 20_000)).unwrap();
        assert!(tokens <= 280);
        assert!(patches(image::DynamicImage::new_rgb8(0, 2)).is_err());
        let mut values = vec![0.; 768];
        values[0] = 1.;
        values[600] = 3.;
        assert_eq!(normalized(&values).unwrap()[0], 1.);
        values[0] = f32::NAN;
        assert!(normalized(&values).is_err());
    }

    #[test]
    #[ignore = "explicit CPU inference comparison using generated red image/query only"]
    fn native_cpu_generated_image_vectors() {
        let root =
            PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").expect("Gemma bundle scope"));
        let reference: serde_json::Value = serde_json::from_slice(
            &fs::read(
                std::env::var_os("OPENPHOTO_GEMMA_REFERENCE").expect("generated reference index"),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(
            reference["corpusFingerprint"],
            "84818a71204f59c593820027bed06c111b208c2b485548b2f3b83c7a97287b30"
        );
        let mut session = GemmaSession::new(&root, Some("cpu")).unwrap();
        let (pixel_values, positions, tokens) = patches(image::DynamicImage::ImageRgb8(
            image::RgbImage::from_pixel(64, 64, image::Rgb([255, 0, 0])),
        ))
        .unwrap();
        let ids = session
            .inner
            .tokenizer()
            .encode(
                format!("<|image>{}<image|>", "<|image|>".repeat(tokens)),
                true,
            )
            .unwrap();
        let digest = |bytes: Vec<u8>| format!("{:x}", Sha256::digest(bytes));
        let pixel_hash = digest(pixel_values.iter().flat_map(|v| v.to_le_bytes()).collect());
        let position_hash = digest(positions.iter().flat_map(|v| v.to_le_bytes()).collect());
        let id_hash = digest(
            ids.get_ids()
                .iter()
                .flat_map(|v| i64::from(*v).to_le_bytes())
                .collect(),
        );
        eprintln!("input hashes pixels={pixel_hash} positions={position_hash} ids={id_hash}; first={:?} last={:?}",&ids.get_ids()[..6],&ids.get_ids()[ids.len()-6..]);
        assert_eq!(
            pixel_hash,
            "9d1b1dce9dcf65865949ae45b6617f62ad88b74abb1662e18dfc5d8910f6fe21"
        );
        assert_eq!(
            position_hash,
            "934c56f857c80d9b0b401aab88a02ba083e0260b922535150e9847071e3c74bc"
        );
        assert_eq!(
            id_hash,
            "3fa33a83870715b50cdc0484b508253a7a38332b1823f8f9a4880237c6474555"
        );
        let query = session.query("a completely red square").unwrap();
        let image = session
            .image(image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
                64,
                64,
                image::Rgb([255, 0, 0]),
            )))
            .unwrap();
        let similarity = |actual: &[f32], rows: &str, id: &str| {
            let row = reference[rows]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["id"] == id)
                .unwrap();
            let expected: Vec<f64> = row["vector"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect();
            assert_eq!(expected.len(), 512);
            let dot = actual
                .iter()
                .zip(&expected)
                .map(|(a, b)| f64::from(*a) * b)
                .sum::<f64>();
            let norm = actual
                .iter()
                .map(|a| f64::from(*a).powi(2))
                .sum::<f64>()
                .sqrt()
                * expected.iter().map(|a| a.powi(2)).sum::<f64>().sqrt();
            dot / norm
        };
        let query_similarity = similarity(&query, "queries", "red-query");
        let image_similarity = similarity(&image, "items", "red");
        let report = serde_json::json!({"key":KEY,"querySimilarity":query_similarity,"imageSimilarity":image_similarity,"query":query,"image":image,"device":"cpu","telemetry":false,"syntheticOnly":true});
        use std::io::Write;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(std::env::var_os("OPENPHOTO_GEMMA_INFERENCE_OUTPUT").expect("new result"))
            .unwrap();
        file.write_all(&serde_json::to_vec_pretty(&report).unwrap())
            .unwrap();
        file.sync_all().unwrap();
        assert!(
            query_similarity > 0.9999 && image_similarity > 0.9999,
            "native/reference mismatch"
        );
        verify_bundle(&root).unwrap();
    }
    #[test]
    fn pinned_text_vision_bundle_has_ten_artifacts_and_no_audio_weights() {
        let manifest = manifest();
        assert_eq!(manifest.files.len(), 10);
        assert_eq!(
            manifest.files.iter().map(|f| f.bytes).sum::<u64>(),
            541792313
        );
        assert!(!manifest.files.iter().any(|f| f.path.contains("audio")));
    }
    #[test]
    #[ignore = "explicit native Gemma compatibility probe against already downloaded pinned artifacts"]
    fn native_cpu_model_contract() {
        let root = verify_bundle(&PathBuf::from(
            std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").expect("Gemma bundle scope"),
        ))
        .unwrap();
        let output = PathBuf::from(
            std::env::var_os("OPENPHOTO_GEMMA_PROBE_OUTPUT").expect("new output path"),
        );
        assert!(!output.exists());
        assert!(!output
            .parent()
            .unwrap()
            .canonicalize()
            .unwrap()
            .starts_with(&root));
        let environment = crate::ai_runtime::environment().unwrap();
        let mut models = Vec::new();
        for name in ["model_quantized.onnx", "vision_encoder_quantized.onnx"] {
            let session = ort::session::Session::builder(&environment)
                .unwrap()
                .with_intra_threads(1)
                .unwrap()
                .commit_from_file(root.join("onnx").join(name))
                .unwrap();
            let outlets = |values: &[ort::value::Outlet]| {
                values
                    .iter()
                    .map(|v| serde_json::json!({"name":v.name(),"type":format!("{:?}",v.dtype())}))
                    .collect::<Vec<_>>()
            };
            models.push(serde_json::json!({"name":name,"inputs":outlets(session.inputs()),"outputs":outlets(session.outputs())}));
        }
        let tokenizer = tokenizers::Tokenizer::from_file(root.join("tokenizer.json")).unwrap();
        let tokens = tokenizer
            .encode("task: search result | query: a completely red square", true)
            .unwrap();
        assert!(!tokens.is_empty());
        verify_bundle(&root).unwrap();
        let report = serde_json::json!({"models":models,"tokenIds":tokens.get_ids(),"cpuLoadPassed":true,"inferencePassed":false,"device":"cpu","telemetry":false});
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
}
