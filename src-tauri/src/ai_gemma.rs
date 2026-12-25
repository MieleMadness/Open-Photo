//! Open Photo policy adapter over the shared native Gemma backend.
#[cfg(test)]
#[path = "ai_gemma_generation_tests.rs"]
mod generation_tests;
#[cfg(all(test, windows, feature = "gpu-recognition"))]
#[path = "ai_gemma_gpu_tests.rs"]
mod gpu_tests;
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
#[cfg(test)]
use std::fs;
use std::path::{Path, PathBuf};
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
/// Why photo recognition last left the GPU. Shared by every session, so one
/// failure does not make each new indexing pass repeat a slow GPU setup.
#[cfg_attr(not(all(windows, feature = "gpu-recognition")), allow(dead_code))]
pub(crate) mod gpu {
    use std::{
        sync::Mutex,
        time::{Duration, Instant},
    };
    pub(crate) const COMPILED: bool = cfg!(all(windows, feature = "gpu-recognition"));
    /// Drivers reset and games free memory, so try again after a while.
    const RETRY: Duration = Duration::from_secs(10 * 60);
    static FAILED: Mutex<Option<(Instant, String)>> = Mutex::new(None);

    pub(super) fn wanted(device: &str, now: Instant) -> bool {
        COMPILED
            && device == "auto"
            && FAILED.lock().is_ok_and(|failed| {
                failed
                    .as_ref()
                    .is_none_or(|(at, _)| now.duration_since(*at) >= RETRY)
            })
    }
    pub(super) fn failed(now: Instant, reason: String) {
        if let Ok(mut failed) = FAILED.lock() {
            *failed = Some((now, reason));
        }
    }
    pub(super) fn working() {
        if let Ok(mut failed) = FAILED.lock() {
            *failed = None;
        }
    }
    pub(crate) fn fallback() -> Option<String> {
        FAILED
            .lock()
            .ok()?
            .as_ref()
            .map(|(_, reason)| reason.clone())
    }

    #[cfg(test)]
    #[test]
    fn a_failure_pauses_gpu_attempts_and_cpu_only_never_uses_the_gpu() {
        let start = Instant::now();
        assert!(!wanted("cpu", start));
        assert_eq!(wanted("auto", start), COMPILED);
        failed(start, "device removed".into());
        assert_eq!(fallback().as_deref(), Some("device removed"));
        assert!(!wanted("auto", start + RETRY / 2));
        assert_eq!(wanted("auto", start + RETRY), COMPILED);
        assert!(!wanted("cpu", start + RETRY));
        working();
        assert!(fallback().is_none());
    }
}

/// Stops the graph that is running when the owner cancels, instead of waiting
/// for it to finish. The caller must still check before publishing a result.
fn stop_when<T>(
    cancelled: &(impl Fn() -> bool + Sync),
    work: impl FnOnce(&miele_photo_ai_native::InferenceRun) -> Result<T, String>,
) -> Result<T, String> {
    use std::sync::mpsc::{channel, RecvTimeoutError};
    let run = miele_photo_ai_native::InferenceRun::new()?;
    // Dropping the sender ends the watcher, also when the work panics.
    let (working, finished) = channel::<()>();
    std::thread::scope(|scope| {
        let watched = &run;
        scope.spawn(move || {
            let interval = std::time::Duration::from_millis(25);
            while finished.recv_timeout(interval) == Err(RecvTimeoutError::Timeout) {
                if cancelled() {
                    // A failed request leaves the ordinary stage checks in charge.
                    let _ = watched.terminate();
                    break;
                }
            }
        });
        let result = work(&run);
        drop(working);
        result
    })
}

pub(crate) struct GemmaSession {
    inner: miele_photo_ai_native::Session,
    /// Set while a GPU graph is in use, to allow one move to CPU.
    gpu_bundle: Option<PathBuf>,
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
    /// The bundle still is the one that this session verified. See the engine.
    pub(crate) fn still_verified(&self) -> bool {
        self.inner.still_verified()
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
        if !with_vision {
            // Typed searches. The same values as the plain graph, about nine times
            // sooner on one thread, and little memory while the model waits.
            return Ok(options
                .with_streamed_text_weights()
                .without_cpu_arena()
                .with_held_files()
                .with_overlapped_query_load());
        }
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
        #[cfg(all(windows, feature = "gpu-recognition"))]
        if with_vision
            && gpu::wanted(
                crate::ai_runtime::normalized_device(device)?,
                std::time::Instant::now(),
            )
        {
            // Setup falls back to CPU inside this load, with the usual threads.
            let options = options
                .with_unpadded_vision()
                .with_directml_vision(miele_photo_ai_native::GpuAdapter::HighPerformance)
                .with_directml_text();
            return Self::load_gpu(root, options, check);
        }
        Ok(Self {
            inner: miele_photo_ai_native::Session::load_checked(
                root,
                options,
                crate::ai_runtime::environment,
                check,
            )?,
            gpu_bundle: None,
        })
    }
    #[cfg(all(windows, feature = "gpu-recognition"))]
    fn load_gpu(
        root: &Path,
        options: miele_photo_ai_native::SessionOptions,
        check: impl FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<Self, String> {
        let inner = miele_photo_ai_native::Session::load_checked(
            root,
            options,
            crate::ai_runtime::environment,
            check,
        )?;
        let status = inner.gpu_status();
        match &status.fallback {
            Some(reason) => gpu::failed(std::time::Instant::now(), reason.clone()),
            None => gpu::working(),
        }
        let gpu_bundle = (status.vision || status.text).then(|| root.to_path_buf());
        Ok(Self { inner, gpu_bundle })
    }
    /// Rebuild on CPU after the GPU fails during a photo. Cancellation is
    /// checked first, and a CPU session never comes back here.
    fn move_to_cpu(
        &mut self,
        error: String,
        mut check: impl FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<(), String> {
        check(Checkpoint::LoadText)?;
        let Some(root) = self.gpu_bundle.clone() else {
            return Err(error);
        };
        gpu::failed(std::time::Instant::now(), error.clone());
        let cpu = Self::load_checked(&root, Some("cpu"), true, 1, check)
            .map_err(|second| format!("{error}. CPU retry failed: {second}"))?;
        *self = cpu;
        Ok(())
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
    /// Runs one short text so that the first search finds the weights in memory.
    /// Ends early, and without an error, once `stop` has asked for it.
    pub(crate) fn warm_up(&mut self, stop: &(impl Fn() -> bool + Sync)) -> Result<(), String> {
        use std::sync::atomic::{AtomicBool, Ordering};
        const STOPPED: &str = "Gemma warm-up stopped";
        // Remember the request. The search behind it can be cancelled meanwhile.
        let stopped = AtomicBool::new(false);
        let stopping = || {
            if stop() {
                stopped.store(true, Ordering::SeqCst);
            }
            stopped.load(Ordering::SeqCst)
        };
        let result = stop_when(&stopping, |run| {
            self.inner.query_with_run("photo", Some(run), |_| {
                if stopping() {
                    Err(STOPPED.into())
                } else {
                    Ok(())
                }
            })
        });
        match result {
            // Any other error means that this session must not be kept.
            Err(error)
                if stopped.load(Ordering::SeqCst)
                    && (error == STOPPED || error.to_lowercase().contains("terminat")) =>
            {
                Ok(())
            }
            result => result.map(|_| ()),
        }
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
        check: impl FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<Vec<f32>, String> {
        self.encode(image, None, check)
    }
    /// Like `image_checked`, and also stops a graph that is already running.
    /// Where photos are recognized now. Changes when a GPU failure moves the
    /// session to CPU.
    pub(crate) fn device(&self) -> &'static str {
        if self.gpu_bundle.is_some() {
            "gpu"
        } else {
            "cpu"
        }
    }
    pub(crate) fn image_until(
        &mut self,
        image: image::DynamicImage,
        cancelled: &(impl Fn() -> bool + Sync),
        check: impl FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<Vec<f32>, String> {
        stop_when(cancelled, |run| self.encode(image, Some(run), check))
    }
    fn encode(
        &mut self,
        image: image::DynamicImage,
        run: Option<&miele_photo_ai_native::InferenceRun>,
        mut check: impl FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<Vec<f32>, String> {
        check(Checkpoint::PrepareImage)?;
        // Consume an owned RGB buffer instead of copying a full camera frame.
        let rgb = image.into_rgb8();
        let (width, height) = rgb.dimensions();
        match self
            .inner
            .image_rgb_with_run(width, height, rgb.as_raw(), run, &mut check)
        {
            Err(error) if self.gpu_bundle.is_some() => {
                self.move_to_cpu(error, &mut check)?;
                self.inner
                    .image_rgb_with_run(width, height, rgb.as_raw(), run, check)
            }
            result => result,
        }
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
