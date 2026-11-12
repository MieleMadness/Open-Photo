//! Pinned Gemma bundle admission for the Windows semantic-backend migration.
//! No network access, source-media writes or legacy-index reuse.
#[cfg(all(test, target_os = "windows"))]
#[path = "ai_gemma_lifetime_tests.rs"]
mod lifetime_tests;
#[cfg(test)]
#[path = "ai_gemma_profile_tests.rs"]
mod profile_tests;

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

pub(crate) const KEY: &str =
    "embeddinggemma2-daa72c51243991dfcaf9f9137d2c573d8f7790c0-q8-affine64-v1-512";
const MAX_PATCHES: usize = 2520;
pub(crate) fn key() -> String {
    format!("{KEY}:{}", crate::image_decode::POLICY)
}
pub(crate) fn validate_query(text: &str) -> Result<&str, String> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 500 {
        return Err("Enter a semantic search phrase of at most 500 characters".into());
    }
    Ok(text)
}

// The pinned JS reference uses a corner-aligned affine bicubic sampler,
// 64 fractional phases and a zero background, rather than a centered resize.
fn affine_rgb(image: image::DynamicImage, width: u32, height: u32) -> image::RgbImage {
    let source = image.to_rgb8();
    let weights = |coordinate: u32, input: u32, output: u32| {
        let p = f64::from(coordinate) * f64::from(input) / f64::from(output);
        let base = p.floor() as i64;
        let t = ((p - p.floor()) * 64.0).round() / 64.0;
        let cubic = |x: f64| {
            let x = x.abs();
            if x <= 1.0 {
                1.5 * x.powi(3) - 2.5 * x.powi(2) + 1.0
            } else if x < 2.0 {
                -0.5 * x.powi(3) + 2.5 * x.powi(2) - 4.0 * x + 2.0
            } else {
                0.0
            }
        };
        (
            base,
            [cubic(t + 1.0), cubic(t), cubic(1.0 - t), cubic(2.0 - t)].map(|v| (v * 4096.0) as i64),
        )
    };
    let xs: Vec<_> = (0..width)
        .map(|x| weights(x, source.width(), width))
        .collect();
    let ys: Vec<_> = (0..height)
        .map(|y| weights(y, source.height(), height))
        .collect();
    image::RgbImage::from_fn(width, height, |x, y| {
        let (sx, wx) = xs[x as usize];
        let (sy, wy) = ys[y as usize];
        let mut values = [0i64; 3];
        for (dy, weight_y) in wy.iter().enumerate() {
            let mut row = [0i64; 3];
            for (dx, weight_x) in wx.iter().enumerate() {
                let px = sx + dx as i64 - 1;
                let py = sy + dy as i64 - 1;
                if px >= 0
                    && py >= 0
                    && px < i64::from(source.width())
                    && py < i64::from(source.height())
                {
                    let pixel = source.get_pixel(px as u32, py as u32);
                    for c in 0..3 {
                        row[c] += i64::from(pixel[c]) * weight_x;
                    }
                }
            }
            for c in 0..3 {
                values[c] += ((row[c] + 2048) >> 12) * weight_y;
            }
        }
        image::Rgb(values.map(|v| ((v + 2048) >> 12).clamp(0, 255) as u8))
    })
}

pub(crate) struct GemmaSession {
    text: ort::session::Session,
    vision: Option<ort::session::Session>,
    tokenizer: tokenizers::Tokenizer,
    #[cfg(test)]
    load_profile: LoadProfile,
    #[cfg(test)]
    image_profile: Option<ImageProfile>,
}

#[cfg(test)]
#[derive(serde::Serialize)]
struct LoadProfile {
    bundle_verification_ms: u128,
    environment_ms: u128,
    text_graph_ms: u128,
    vision_graph_ms: u128,
    tokenizer_ms: u128,
}
#[cfg(test)]
#[derive(serde::Serialize)]
struct ImageProfile {
    preprocessing_and_tensors_ms: u128,
    vision_stage_ms: u128,
    text_stage_ms: u128,
}

fn normalized(values: &[f32]) -> Result<Vec<f32>, String> {
    if values.len() != 768 || values.iter().any(|v| !v.is_finite()) {
        return Err("Gemma returned an invalid embedding".into());
    }
    let norm = values[..512]
        .iter()
        .map(|v| f64::from(*v).powi(2))
        .sum::<f64>()
        .sqrt();
    if !norm.is_finite() || norm == 0.0 {
        return Err("Gemma returned an empty embedding".into());
    }
    Ok(values[..512]
        .iter()
        .map(|v| (f64::from(*v) / norm) as f32)
        .collect())
}

/// Full-frame resize/patchification is separate from OpenCLIP's center crop.
fn patches(image: image::DynamicImage) -> Result<(Vec<f32>, Vec<i64>, usize), String> {
    let (width, height) = (image.width() as f64, image.height() as f64);
    if width == 0.0 || height == 0.0 {
        return Err("Empty Gemma image".into());
    }
    let factor = ((MAX_PATCHES * 256) as f64 / (width * height)).sqrt();
    let mut h = ((factor * height / 48.0).floor() as u32) * 48;
    let mut w = ((factor * width / 48.0).floor() as u32) * 48;
    if h == 0 && w == 0 {
        return Err("Invalid Gemma resize".into());
    }
    if h == 0 {
        h = 48;
        w = ((width / height).floor() as u32)
            .saturating_mul(48)
            .min(13440);
    } else if w == 0 {
        w = 48;
        h = ((height / width).floor() as u32)
            .saturating_mul(48)
            .min(13440);
    }
    let count = (w / 16) as usize * (h / 16) as usize;
    if count == 0 || count > MAX_PATCHES {
        return Err("Gemma image exceeds patch budget".into());
    }
    let rgb = affine_rgb(image, w, h);
    let mut pixels = vec![0f32; MAX_PATCHES * 768];
    let mut positions = vec![-1i64; MAX_PATCHES * 2];
    let mut offset = 0;
    for row in 0..h / 16 {
        for col in 0..w / 16 {
            let patch = (row * (w / 16) + col) as usize;
            positions[patch * 2] = i64::from(col);
            positions[patch * 2 + 1] = i64::from(row);
            for dy in 0..16 {
                for dx in 0..16 {
                    for c in 0..3 {
                        pixels[offset] =
                            f32::from(rgb.get_pixel(col * 16 + dx, row * 16 + dy)[c]) / 255.0;
                        offset += 1;
                    }
                }
            }
        }
    }
    Ok((pixels, positions, count / 9))
}

impl GemmaSession {
    /// Only constructed after complete pinned-bundle verification succeeds.
    pub(crate) fn model_key(&self) -> String {
        key()
    }
    pub(crate) fn new(root: &Path, device: Option<&str>) -> Result<Self, String> {
        Self::load(root, device, true)
    }
    pub(crate) fn new_query(root: &Path, device: Option<&str>) -> Result<Self, String> {
        Self::load(root, device, false)
    }
    fn load(root: &Path, device: Option<&str>, with_vision: bool) -> Result<Self, String> {
        Self::load_with_threads(root, device, with_vision, 1)
    }
    // Private construction path for bounded, object-scoped diagnostics. Public app paths use one.
    fn load_with_threads(
        root: &Path,
        device: Option<&str>,
        with_vision: bool,
        intra_threads: usize,
    ) -> Result<Self, String> {
        if !matches!(intra_threads, 1 | 2 | 4) {
            return Err("Gemma thread probe supports only 1, 2 or 4 intra-op threads".into());
        }
        crate::ai_runtime::normalized_device(device)?;
        #[cfg(test)]
        let phase = std::time::Instant::now();
        let root = verify_bundle(root)?;
        #[cfg(test)]
        let bundle_verification_ms = phase.elapsed().as_millis();
        #[cfg(test)]
        let phase = std::time::Instant::now();
        let environment = crate::ai_runtime::environment()?;
        #[cfg(test)]
        let environment_ms = phase.elapsed().as_millis();
        // Gemma's GPU provider remains unvalidated; CPU is explicit for both preferences.
        let load = |name: &str| -> Result<ort::session::Session, String> {
            ort::session::Session::builder(&environment)
                .map_err(|e| e.to_string())?
                .with_intra_threads(intra_threads)
                .map_err(|e| e.to_string())?
                .commit_from_file(root.join("onnx").join(name))
                .map_err(|e| format!("Cannot load Gemma {name}: {e}"))
        };
        #[cfg(test)]
        let phase = std::time::Instant::now();
        let text = load("model_quantized.onnx")?;
        #[cfg(test)]
        let text_graph_ms = phase.elapsed().as_millis();
        #[cfg(test)]
        let phase = std::time::Instant::now();
        let vision = if with_vision {
            Some(load("vision_encoder_quantized.onnx")?)
        } else {
            None
        };
        #[cfg(test)]
        let vision_graph_ms = phase.elapsed().as_millis();
        #[cfg(test)]
        let phase = std::time::Instant::now();
        let tokenizer = tokenizers::Tokenizer::from_file(root.join("tokenizer.json"))
            .map_err(|e| e.to_string())?;
        Ok(Self {
            text,
            vision,
            tokenizer,
            #[cfg(test)]
            load_profile: LoadProfile {
                bundle_verification_ms,
                environment_ms,
                text_graph_ms,
                vision_graph_ms,
                tokenizer_ms: phase.elapsed().as_millis(),
            },
            #[cfg(test)]
            image_profile: None,
        })
    }
    fn embed(&mut self, text: &str, features: Vec<f32>, tokens: usize) -> Result<Vec<f32>, String> {
        let encoding = self
            .tokenizer
            .encode(text, true)
            .map_err(|e| e.to_string())?;
        let ids: Vec<i64> = encoding.get_ids().iter().map(|id| i64::from(*id)).collect();
        if ids.is_empty() || ids.len() > 4096 || features.len() != tokens * 512 {
            return Err("Invalid Gemma input contract".into());
        }
        let image_id = self
            .tokenizer
            .token_to_id("<|image|>")
            .ok_or("Gemma image token missing")?;
        if encoding
            .get_ids()
            .iter()
            .filter(|id| **id == image_id)
            .count()
            != tokens
        {
            return Err("Gemma image token/feature mismatch".into());
        }
        let tensor = |shape: Vec<usize>, values: Vec<f32>| {
            ort::value::Tensor::from_array((shape, values.into_boxed_slice()))
                .map_err(|e| e.to_string())
        };
        let input_ids =
            ort::value::Tensor::from_array(([1, ids.len()], ids.clone().into_boxed_slice()))
                .map_err(|e| e.to_string())?;
        let attention = ort::value::Tensor::from_array((
            [1, ids.len()],
            vec![1i64; ids.len()].into_boxed_slice(),
        ))
        .map_err(|e| e.to_string())?;
        let outputs=self.text.run(ort::inputs!["input_ids"=>input_ids,"attention_mask"=>attention,
            "image_features"=>tensor(vec![tokens,512],features)?,"video_features"=>tensor(vec![0,512],vec![])?,"audio_features"=>tensor(vec![0,512],vec![])?]).map_err(|e|e.to_string())?;
        let (_, values) = outputs["sentence_embedding"]
            .try_extract_tensor::<f32>()
            .map_err(|e| e.to_string())?;
        normalized(values)
    }
    pub(crate) fn query(&mut self, text: &str) -> Result<Vec<f32>, String> {
        let text = validate_query(text)?;
        self.embed(&format!("task: search result | query: {text}"), vec![], 0)
    }
    pub(crate) fn image(&mut self, image: image::DynamicImage) -> Result<Vec<f32>, String> {
        #[cfg(test)]
        let phase = std::time::Instant::now();
        let (pixels, positions, tokens) = patches(image)?;
        let pixels =
            ort::value::Tensor::from_array(([1, MAX_PATCHES, 768], pixels.into_boxed_slice()))
                .map_err(|e| e.to_string())?;
        let positions =
            ort::value::Tensor::from_array(([1, MAX_PATCHES, 2], positions.into_boxed_slice()))
                .map_err(|e| e.to_string())?;
        #[cfg(test)]
        let preprocessing_and_tensors_ms = phase.elapsed().as_millis();
        #[cfg(test)]
        let phase = std::time::Instant::now();
        let features = {
            let outputs = self
                .vision
                .as_mut()
                .ok_or("Gemma image session is unavailable")?
                .run(ort::inputs!["pixel_values"=>pixels,"pixel_position_ids"=>positions])
                .map_err(|e| e.to_string())?;
            let (_, values) = outputs["image_features"]
                .try_extract_tensor::<f32>()
                .map_err(|e| e.to_string())?;
            values.to_vec()
        };
        #[cfg(test)]
        let vision_stage_ms = phase.elapsed().as_millis();
        #[cfg(test)]
        let phase = std::time::Instant::now();
        let result = self.embed(
            &format!("<|image>{}<image|>", "<|image|>".repeat(tokens)),
            features,
            tokens,
        )?;
        #[cfg(test)]
        {
            self.image_profile = Some(ImageProfile {
                preprocessing_and_tensors_ms,
                vision_stage_ms,
                text_stage_ms: phase.elapsed().as_millis(),
            });
        }
        Ok(result)
    }
    pub(crate) fn query_token_count(&self, text: &str) -> Result<usize, String> {
        let text = validate_query(text)?;
        self.tokenizer
            .encode(format!("task: search result | query: {text}"), true)
            .map(|e| e.len())
            .map_err(|e| e.to_string())
    }
}

#[derive(Deserialize)]
struct Artifact {
    path: String,
    bytes: u64,
    sha256: String,
}
#[derive(Deserialize)]
struct Manifest {
    files: Vec<Artifact>,
}

fn manifest() -> Manifest {
    serde_json::from_str(include_str!("../../config/gemma-models.json"))
        .expect("compiled Gemma manifest")
}

fn ordinary(path: &Path, file: bool) -> Result<(), String> {
    for (index, ancestor) in path.ancestors().enumerate() {
        let metadata = fs::symlink_metadata(ancestor).map_err(|e| e.to_string())?;
        if metadata.file_type().is_symlink()
            || (index == 0 && file && !metadata.is_file())
            || ((index != 0 || !file) && !metadata.is_dir())
        {
            return Err("Gemma requires ordinary local paths".into());
        }
    }
    Ok(())
}

pub(crate) fn verify_bundle(root: &Path) -> Result<PathBuf, String> {
    let root = std::path::absolute(root).map_err(|e| e.to_string())?;
    ordinary(&root, false)?;
    let manifest = manifest();
    let allowed: std::collections::HashSet<_> =
        manifest.files.iter().map(|f| f.path.as_str()).collect();
    for entry in fs::read_dir(&root).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        if ty.is_dir() && name == "onnx" {
            for child in fs::read_dir(entry.path()).map_err(|e| e.to_string())? {
                let child = child.map_err(|e| e.to_string())?;
                let name = format!("onnx/{}", child.file_name().to_string_lossy());
                if !child.file_type().map_err(|e| e.to_string())?.is_file()
                    || !allowed.contains(name.as_str())
                {
                    return Err("Unlisted Gemma bundle artifact".into());
                }
            }
        } else if !ty.is_file() || !allowed.contains(name.as_str()) {
            return Err("Unlisted Gemma bundle artifact".into());
        }
    }
    for entry in &manifest.files {
        let path = root.join(&entry.path);
        ordinary(&path, true)?;
        let mut file = fs::File::open(&path).map_err(|e| e.to_string())?;
        if file.metadata().map_err(|e| e.to_string())?.len() != entry.bytes {
            return Err(format!("Gemma artifact size mismatch: {}", entry.path));
        }
        let mut hash = Sha256::new();
        let mut buffer = [0u8; 65536];
        let mut bytes = 0u64;
        loop {
            let count = file.read(&mut buffer).map_err(|e| e.to_string())?;
            if count == 0 {
                break;
            }
            bytes += count as u64;
            if bytes > entry.bytes {
                return Err("Gemma artifact changed during verification".into());
            }
            hash.update(&buffer[..count]);
        }
        if bytes != entry.bytes || format!("{:x}", hash.finalize()) != entry.sha256 {
            return Err(format!("Gemma artifact checksum mismatch: {}", entry.path));
        }
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;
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
            .tokenizer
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
