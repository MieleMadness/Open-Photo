//! Phase measurements only; clocks and profile fields are absent from shipping builds.
use super::*;
use std::{io::Write, time::Instant};

fn memory() -> serde_json::Value {
    #[cfg(windows)]
    {
        super::lifetime_tests::memory()
    }
    #[cfg(not(windows))]
    {
        serde_json::Value::Null
    }
}

fn fixture(index: usize) -> image::DynamicImage {
    let (width, height) = [(64, 64), (240, 80), (48, 192)][index];
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(
        width,
        height,
        |x, y| match index {
            0 => image::Rgb([255, 0, 0]),
            1 => image::Rgb([
                (x * 255 / (width - 1)) as u8,
                (y * 255 / (height - 1)) as u8,
                64,
            ]),
            _ => image::Rgb(if (x / 8 + y / 8) % 2 == 0 {
                [255; 3]
            } else {
                [0; 3]
            }),
        },
    ))
}

#[test]
fn unsupported_thread_counts_fail_before_model_access() {
    for count in [0, 3, 5, usize::MAX] {
        assert!(GemmaSession::load_with_threads(
            Path::new("unused-model-path"),
            Some("cpu"),
            true,
            count
        )
        .err()
        .unwrap()
        .contains("1, 2 or 4"));
    }
}

#[test]
#[ignore = "explicit generated-only phase probe with an existing pinned bundle and new output path"]
fn native_cpu_phase_profile() {
    let root = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").expect("existing bundle"));
    let output =
        PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_PHASE_OUTPUT").expect("new report"));
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(root.canonicalize().unwrap()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .unwrap();
    let label = std::env::var("OPENPHOTO_GEMMA_PROFILE_LABEL").expect("explicit build label");
    assert!(matches!(
        label.as_str(),
        "ordinary-test" | "optimized-hotpaths-test"
    ));
    let threads: usize = std::env::var("OPENPHOTO_GEMMA_PROFILE_THREADS")
        .unwrap_or_else(|_| "1".into())
        .parse()
        .unwrap();
    assert!(matches!(threads, 1 | 2 | 4));
    let descriptions = [
        "a completely red square",
        "a colorful gradient landscape",
        "a black and white checkerboard",
    ];
    let mut steps = vec![serde_json::json!({"phase":"before-load","memory":memory()})];
    let start = Instant::now();
    let mut session = GemmaSession::load_with_threads(&root, Some("cpu"), true, threads).unwrap();
    steps.push(serde_json::json!({"phase":"image-session-load","milliseconds":start.elapsed().as_millis(),"stages":session.inner.load_profile(),"memory":memory()}));
    let mut images = Vec::<Vec<f32>>::new();
    let mut queries = Vec::<Vec<f32>>::new();
    for pass in 0..2 {
        for (index, description) in descriptions.iter().enumerate() {
            let start = Instant::now();
            let image = session.image(fixture(index)).unwrap();
            steps.push(serde_json::json!({"phase":"image","pass":pass,"fixture":index,"milliseconds":start.elapsed().as_millis(),"stages":session.inner.image_profile(),"memory":memory()}));
            let start = Instant::now();
            let query = session.query(description).unwrap();
            steps.push(serde_json::json!({"phase":"query","pass":pass,"fixture":index,"milliseconds":start.elapsed().as_millis(),"memory":memory()}));
            images.push(image);
            queries.push(query);
        }
    }
    drop(session);
    steps.push(serde_json::json!({"phase":"image-session-dropped","memory":memory()}));
    let start = Instant::now();
    let mut session = GemmaSession::load_with_threads(&root, Some("cpu"), false, threads).unwrap();
    assert!(!session.inner.has_vision());
    steps.push(serde_json::json!({"phase":"query-session-load","milliseconds":start.elapsed().as_millis(),"stages":session.inner.load_profile(),"memory":memory()}));
    for (index, description) in descriptions.iter().enumerate() {
        let start = Instant::now();
        queries.push(session.query(description).unwrap());
        steps.push(serde_json::json!({"phase":"query-only","fixture":index,"milliseconds":start.elapsed().as_millis(),"memory":memory()}));
    }
    drop(session);
    steps.push(serde_json::json!({"phase":"query-session-dropped","memory":memory()}));
    let mut max_delta = 0f32;
    for vectors in [&images, &queries] {
        for (index, vector) in vectors.iter().enumerate() {
            assert_eq!(vector.len(), 512);
            assert!(vector.iter().all(|v| v.is_finite()));
            let norm = vector
                .iter()
                .map(|v| f64::from(*v).powi(2))
                .sum::<f64>()
                .sqrt();
            assert!((norm - 1.).abs() < 1e-5);
            for (a, b) in vector.iter().zip(&vectors[index % 3]) {
                max_delta = max_delta.max((a - b).abs());
            }
        }
    }
    assert!(max_delta < 1e-5);
    verify_bundle(&root).unwrap();
    let cases:Vec<_>=(0..3).map(|index| {
        let image=fixture(index).to_rgb8();
        serde_json::json!({"index":index,"width":image.width(),"height":image.height(),"rgbSha256":format!("{:x}",Sha256::digest(image.as_raw())),"image":images[index],"query":queries[index]})
    }).collect();
    let report = serde_json::json!({"schema":2,"kind":"native-gemma-phase-profile","appVersion":env!("CARGO_PKG_VERSION"),"buildLabel":label,"debugAssertions":cfg!(debug_assertions),"key":key(),"device":"cpu","intraThreads":threads,"syntheticOnly":true,"imageEncodes":6,"queryEncodes":9,"maxRepeatDelta":max_delta,"tolerance":1e-5,"image":images[0],"query":queries[0],"cases":cases,"steps":steps,"bundleReverified":true,"releaseBenchmark":false,"resourceAcceptance":"unresolved","memoryScope":"Whole test process: phase snapshots and OS cumulative peak working set, not allocation ownership or leak freedom."});
    file.write_all(&serde_json::to_vec_pretty(&report).unwrap())
        .unwrap();
    file.sync_all().unwrap();
}

#[test]
#[ignore = "requires the pinned Gemma bundle and a new directory for generated-only CPU profiles"]
fn gemma_provider_profiles() {
    use crate::ai_quality_tests::providers::summarize_trace;
    use serde_json::json;
    let root = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").expect("bundle"));
    let output = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_TRACES").expect("new directory"));
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(root.canonicalize().unwrap()));
    fs::create_dir(&output).unwrap();
    let output = output.canonicalize().unwrap();
    let mut runs = Vec::new();
    let mut images = Vec::new();
    let mut queries = Vec::new();
    for device in ["cpu", "auto"] {
        for vision in [true, false] {
            let scope = if vision { "image" } else { "query" };
            let directory = output.join(format!("{device}-{scope}"));
            let options = GemmaSession::session_options(Some(device), vision, 1).unwrap();
            let mut session = GemmaSession {
                inner: miele_photo_ai_native::Session::load_profiled(
                    &root,
                    options,
                    crate::ai_runtime::environment,
                    &directory,
                )
                .unwrap(),
                gpu_bundle: None,
            };
            assert_eq!(session.inner.has_vision(), vision);
            if vision {
                images.push(session.image(fixture(0)).unwrap());
            }
            queries.push(session.query("a completely red square").unwrap());
            let profiles = session.inner.finish_profiles().unwrap();
            assert_eq!(profiles.len(), if vision { 2 } else { 1 });
            let mut traces = Vec::new();
            for path in profiles {
                let trace = summarize_trace(&path, &directory);
                let kernels = trace["kernels"].as_object().unwrap();
                assert_eq!(kernels.len(), 1, "{trace}");
                assert!(kernels["CPUExecutionProvider"].as_u64().unwrap() > 0);
                traces.push(trace);
            }
            runs.push(json!({"device": device, "scope": scope, "traces": traces}));
        }
    }
    let mut max_delta = 0.0_f32;
    for group in [&images, &queries] {
        for vector in group {
            assert_eq!(vector.len(), 512);
            assert!(vector.iter().all(|v| v.is_finite()));
            let norm = vector
                .iter()
                .map(|v| f64::from(*v).powi(2))
                .sum::<f64>()
                .sqrt();
            assert!((norm - 1.0).abs() < 1e-5);
            for (a, b) in vector.iter().zip(&group[0]) {
                max_delta = max_delta.max((a - b).abs());
            }
        }
    }
    assert!(max_delta < 1e-5);
    verify_bundle(&root).unwrap();
    let report = json!({
        "kind":"gemma-provider-profiles", "appVersion":env!("CARGO_PKG_VERSION"),
        "runtime":ort::info(), "key":key(), "syntheticOnly":true,
        "manifestSha256":format!("{:x}", Sha256::digest(miele_photo_ai_native::PINNED_MANIFEST_JSON)),
        "maxDelta":max_delta, "runs":runs
    });
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output.join("summary.json"))
        .unwrap();
    file.write_all(&serde_json::to_vec_pretty(&report).unwrap())
        .unwrap();
    file.sync_all().unwrap();
}

#[test]
#[ignore = "generated 24 MP input, verified bundle and fresh reference file required"]
fn large_source_reference() {
    let root = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").unwrap());
    let output = PathBuf::from(std::env::var_os("OPENPHOTO_LARGE_REPORT").unwrap());
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(root.canonicalize().unwrap()));
    let mut file = fs::File::create_new(output).unwrap();
    let mut session = GemmaSession::load_with_threads(&root, Some("cpu"), true, 1).unwrap();
    let rgb = image::RgbImage::from_fn(6000, 4000, |x, y| {
        image::Rgb([(x * 255 / 5999) as u8, (y * 255 / 3999) as u8, 64])
    });
    let hash = format!("{:x}", Sha256::digest(rgb.as_raw()));
    let start = Instant::now();
    let vector = session.image(image::DynamicImage::ImageRgb8(rgb)).unwrap();
    let elapsed = start.elapsed().as_millis();
    let query = session.query("a colorful gradient landscape").unwrap();
    for values in [&vector, &query] {
        assert_eq!(values.len(), 512);
        assert!(values.iter().all(|value| value.is_finite()));
    }
    drop(session);
    verify_bundle(&root).unwrap();
    let report = serde_json::json!({
        "kind":"generated-gradient-6000x4000-cpu-v1","key":key(),"syntheticOnly":true,
        "rgbSha256":hash,"image":vector,"query":query,"imageMs":elapsed,"memory":memory()
    });
    file.write_all(&serde_json::to_vec(&report).unwrap())
        .unwrap();
    file.sync_all().unwrap();
    println!("24 MP image {elapsed} ms, memory {}", memory());
}

/// Same generated pixels and text as the isolated Offline ZIP probe. Retain
/// one vision session and release admission between units as the indexer does.
#[test]
#[ignore = "explicit mixed playback load with a verified local model and saved synthetic reference"]
fn concurrent_large_source_parity() {
    let root = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").unwrap());
    let reference = fs::read(std::env::var_os("OPENPHOTO_LARGE_REPORT").unwrap()).unwrap();
    let report: serde_json::Value = serde_json::from_slice(&reference).unwrap();
    assert_eq!(report["kind"], "generated-gradient-6000x4000-cpu-v1");
    assert_eq!(report["syntheticOnly"], true);
    assert_eq!(report["key"], key());
    // Optional bridge for an isolated test process. Forward only playback
    // priority events from the generated video harness, never paths or media.
    if std::env::var_os("OPENPHOTO_TEST_PLAYBACK_STDIN").is_some() {
        std::thread::spawn(|| {
            use std::io::Read;
            let mut byte = [0];
            while std::io::stdin().read_exact(&mut byte).is_ok() {
                if byte == [1] {
                    crate::ai_work_gate::video_playback_priority();
                    println!("playback priority received");
                }
            }
        });
    }
    let trace = std::env::var_os("OPENPHOTO_TEST_STAGE_TIMING").is_some();
    let origin = Instant::now();
    let checkpoint = |point| {
        crate::ai_work_gate::playback_checkpoint(|| false);
        if trace && point != miele_photo_ai_native::Checkpoint::ArtifactRead {
            println!("stage {point:?} {:?}", origin.elapsed());
        }
        Ok(())
    };
    let _resident = crate::ai_work_gate::retained(|| false).unwrap();
    let startup = crate::ai_work_gate::background(|| false).unwrap();
    let mut session = GemmaSession::new_checked(&root, Some("cpu"), checkpoint).unwrap();
    drop(startup);
    for pass in 1..=5 {
        let started = Instant::now();
        let image = {
            let _permit = crate::ai_work_gate::background(|| false).unwrap();
            let rgb = image::RgbImage::from_fn(6000, 4000, |x, y| {
                image::Rgb([(x * 255 / 5999) as u8, (y * 255 / 3999) as u8, 64])
            });
            assert_eq!(
                format!("{:x}", Sha256::digest(rgb.as_raw())),
                report["rgbSha256"]
            );
            session
                .image_checked(image::DynamicImage::ImageRgb8(rgb), checkpoint)
                .unwrap()
        };
        let query = {
            let _permit = crate::ai_work_gate::background(|| false).unwrap();
            session
                .query_checked("a colorful gradient landscape", checkpoint)
                .unwrap()
        };
        let mut delta = 0.0_f64;
        for (label, result) in [("image", image), ("query", query)] {
            let expected = report[label].as_array().unwrap();
            assert_eq!(expected.len(), 512);
            assert_eq!(result.len(), expected.len());
            for (actual, reference) in result.iter().zip(expected) {
                let difference = (f64::from(*actual) - reference.as_f64().unwrap()).abs();
                assert!(difference <= 1e-5);
                delta = delta.max(difference);
            }
        }
        println!(
            "pair {pass} {:?} delta {delta} memory {}",
            started.elapsed(),
            memory()
        );
    }
    drop(session);
    verify_bundle(&root).unwrap();
}

// Generate the encoded files once. Offline reads these exact bytes through its
// ZIP host so differences in encoder versions cannot mask a decoder regression.
#[test]
#[ignore = "writes a new synthetic comparison directory and needs the verified CPU bundle"]
fn varied_archive_reference() {
    archive_reference(false);
}

#[test]
#[ignore = "writes a full synthetic desktop batch and needs the verified CPU bundle"]
fn full_batch_archive_reference() {
    archive_reference(true);
}

fn archive_reference(full_batch: bool) {
    let bundle = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").unwrap());
    let out = PathBuf::from(std::env::var_os("OP_VARIETY_DIR").unwrap());
    assert!(!out
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(bundle.canonicalize().unwrap()));
    fs::create_dir(&out).unwrap();
    let mut session = GemmaSession::load_with_threads(&bundle, Some("cpu"), true, 1).unwrap();
    let mut cases = Vec::new();
    let mut fixtures = vec![
        ("portrait.jpg", 4032, 3024, 6u8, "vertical colored stripes"),
        ("wide.jpg", 4097, 513, 2, "wide mirrored landscape"),
        ("alpha.png", 1537, 2049, 1, "transparent blue tiles"),
    ];
    let kind = if full_batch {
        // Complete the EXIF transforms and include the archive host's 25 MP ceiling.
        fixtures.extend([
            ("half-turn.jpg", 1601, 1201, 3, "upside down pattern"),
            ("flipped.jpg", 640, 960, 4, "reflected colors"),
            ("transpose.jpg", 301, 199, 5, "diagonal gradient"),
            ("transverse.jpg", 1280, 721, 7, "red and green tiles"),
            ("limit.jpg", 6250, 4000, 8, "a tall colorful mosaic"),
        ]);
        "desktop-batch-v1"
    } else {
        "oriented-archive-v1"
    };
    for (name, w, h, orientation, query) in fixtures {
        let path = out.join(name);
        let mut bytes = Vec::new();
        if name.ends_with(".jpg") {
            let image = image::RgbImage::from_fn(w, h, |x, y| {
                image::Rgb([
                    (x * 255 / (w - 1)) as u8,
                    (y * 255 / (h - 1)) as u8,
                    if (x / 113 + y / 173) % 2 == 0 {
                        35
                    } else {
                        205
                    },
                ])
            });
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 90)
                .encode_image(&image)
                .unwrap();
            // EXIF APP1 segment with a single little-endian orientation tag.
            let mut exif=*b"\xff\xe1\x00\x22Exif\x00\x00II\x2a\x00\x08\x00\x00\x00\x01\x00\x12\x01\x03\x00\x01\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00";
            exif[28] = orientation;
            bytes.splice(2..2, exif);
        } else {
            let rgba = image::RgbaImage::from_fn(w, h, |x, y| {
                image::Rgba([
                    (x / 11) as u8,
                    (y / 13) as u8,
                    216,
                    [0, 64, 180, 255][((x / 99 + y / 57) % 4) as usize],
                ])
            });
            rgba.write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        }
        assert!(bytes.len() <= 4 * 1024 * 1024);
        fs::File::create_new(&path)
            .unwrap()
            .write_all(&bytes)
            .unwrap();
        let image = crate::image_decode::decode(&path).unwrap();
        let (width, height) = (image.width(), image.height());
        assert_eq!(
            (width, height),
            if orientation >= 5 { (h, w) } else { (w, h) }
        );
        let rgb_hash = format!("{:x}", Sha256::digest(image.to_rgb8().as_raw()));
        let vector = session.image(image).unwrap();
        let text = session.query(query).unwrap();
        for v in [&vector, &text] {
            assert_eq!(v.len(), 512);
            assert!(v.iter().all(|n| n.is_finite()));
        }
        cases.push(serde_json::json!({"name":name,"width":width,"height":height,"sha256":format!("{:x}",Sha256::digest(&bytes)),
            "rgbSha256":rgb_hash,"text":query,"image":vector,"query":text}));
        println!(
            "{name} {width}x{height} {} bytes, memory {}",
            bytes.len(),
            memory()
        );
    }
    drop(session);
    verify_bundle(&bundle).unwrap();
    let data = serde_json::json!({"kind":kind,"syntheticOnly":true,"key":key(),"cases":cases});
    fs::File::create_new(out.join("reference.json"))
        .unwrap()
        .write_all(&serde_json::to_vec(&data).unwrap())
        .unwrap();
}
