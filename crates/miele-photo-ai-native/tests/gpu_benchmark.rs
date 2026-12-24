//! Small CPU and GPU comparisons on generated photos. One mode per process so
//! an external sampler can attribute memory. Nothing here reads a library.
#![cfg(all(windows, feature = "diagnostics"))]
use miele_photo_ai_native::{GpuAdapter, InferenceRun, PreparedImage, Session, SessionOptions};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

/// Common camera, phone and screenshot shapes, both rotations and 25 MP.
const SHAPES: [(u32, u32); 8] = [
    (4000, 3000),
    (3000, 4000),
    (6000, 4167),
    (4000, 3000),
    (1920, 1080),
    (1080, 1920),
    (4000, 3000),
    (2048, 2048),
];

fn photo(width: u32, height: u32, seed: u32) -> Vec<u8> {
    let mut rgb = Vec::with_capacity((width * height * 3) as usize);
    for y in 0..height {
        for x in 0..width {
            let (u, v) = (x * 255 / width, y * 255 / height);
            let block = ((x * 12 / width + y * 9 / height + seed) % 5) * 40;
            rgb.push((u + block + seed * 29) as u8);
            rgb.push((v + block / 2 + seed * 53) as u8);
            rgb.push(((u ^ v) + seed * 11) as u8);
        }
    }
    rgb
}

fn ms(value: Duration) -> f64 {
    (value.as_secs_f64() * 10_000.0).round() / 10.0
}

fn bundle() -> PathBuf {
    PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").expect("verified bundle"))
}

fn compact(threads: usize) -> SessionOptions {
    SessionOptions::new(true, threads)
        .unwrap()
        .with_balanced_cpu_scheduling()
        .with_parallel_cpu_load()
        .with_unpadded_vision()
        .without_cpu_arena()
        .with_streamed_text_weights()
        .with_streamed_vision_weights()
}

fn options(mode: &str) -> SessionOptions {
    let adapter = GpuAdapter::HighPerformance;
    match mode {
        // The policy Open Photo ships today.
        "app-cpu" => SessionOptions::new(true, 1).unwrap(),
        "cpu4" => compact(4),
        "gpu-vision" => compact(4).with_directml_vision(adapter),
        "gpu-full" => compact(4)
            .with_directml_vision(adapter)
            .with_directml_text(),
        _ => panic!("unknown mode {mode}"),
    }
}

#[test]
#[ignore = "verified local bundle, generated photos, one mode per process"]
fn compare_mode() {
    let mode = std::env::var("OPENPHOTO_BENCH_MODE").expect("mode");
    let batch: usize = std::env::var("OPENPHOTO_BENCH_BATCH").map_or(0, |v| v.parse().unwrap());
    let count: usize = std::env::var("OPENPHOTO_BENCH_COUNT").map_or(8, |v| v.parse().unwrap());
    let reference = std::env::var_os("OPENPHOTO_BENCH_REFERENCE").map(PathBuf::from);
    assert!(count <= SHAPES.len() && batch <= 8);
    let env = ort::init()
        .with_name("GPU comparison")
        .with_telemetry(false)
        .build()
        .unwrap();
    let started = Instant::now();
    let mut session = Session::load(&bundle(), options(&mode), || Ok(env)).unwrap();
    let load = started.elapsed();
    let status = session.gpu_status().clone();
    let gpu = mode.starts_with("gpu");
    assert_eq!(status.vision, gpu, "{:?}", status.fallback);
    assert_eq!(status.text, mode == "gpu-full", "{:?}", status.fallback);

    let mut vectors = Vec::new();
    let mut times = Vec::new();
    let mut stages = Vec::new();
    if batch == 0 {
        for (seed, (w, h)) in SHAPES.into_iter().take(count).enumerate() {
            let rgb = photo(w, h, seed as u32);
            let started = Instant::now();
            vectors.push(session.image_rgb(w, h, &rgb).unwrap());
            times.push(ms(started.elapsed()));
            stages.push(serde_json::to_value(session.image_profile().unwrap()).unwrap());
        }
    } else {
        // One shape, so every group is full. Repeats after the first are warm.
        let started = Instant::now();
        let images: Vec<_> = (0..batch as u32)
            .map(|seed| PreparedImage::new(4000, 3000, photo(4000, 3000, seed)).unwrap())
            .collect();
        println!("prepared {} in {:?}", images.len(), started.elapsed());
        for _ in 0..4 {
            let started = Instant::now();
            vectors = session
                .prepared_batch_with_run(&images, None, |_| Ok(()))
                .unwrap();
            times.push(ms(started.elapsed()) / batch as f64);
        }
        for (image, expected) in images.iter().zip(&vectors) {
            let single = session
                .prepared_batch_with_run(std::slice::from_ref(image), None, |_| Ok(()))
                .unwrap();
            assert!(difference(&single[0], expected) <= 1e-5);
        }
    }
    let queries: Vec<_> = (0..3)
        .map(|_| {
            let started = Instant::now();
            session.query("a colorful landscape at sunset").unwrap();
            ms(started.elapsed())
        })
        .collect();
    let mut delta = None;
    if let (Some(path), 0) = (reference, batch) {
        if mode == "cpu4" && !path.exists() {
            std::fs::write(&path, serde_json::to_vec(&vectors).unwrap()).unwrap();
        }
        let expected: Vec<Vec<f32>> =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        delta = vectors
            .iter()
            .zip(&expected)
            .map(|(a, b)| difference(a, b))
            .reduce(f32::max);
    }
    println!(
        "RESULT {}",
        serde_json::json!({
            "mode": mode, "batch": batch, "loadMs": ms(load), "perPhotoMs": times,
            "stages": stages, "queryMs": queries, "maxDifference": delta,
        })
    );
    if let Some(delta) = delta {
        assert!(delta <= 1e-5, "difference {delta:e}");
    }
}

fn difference(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!((a.len(), b.len()), (512, 512));
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0, f32::max)
}

/// Stop during each GPU stage, then reuse the same session.
#[test]
#[ignore = "verified local bundle and DirectML hardware"]
fn stop_gpu_photo_and_reuse_session() {
    let env = ort::init()
        .with_name("GPU cancellation")
        .with_telemetry(false)
        .build()
        .unwrap();
    let mut session = Session::load(&bundle(), options("gpu-full"), || Ok(env)).unwrap();
    let images: Vec<_> = (0..4)
        .map(|seed| PreparedImage::new(1600, 1200, photo(1600, 1200, seed)).unwrap())
        .collect();
    let expected = session
        .prepared_batch_with_run(&images[..1], None, |_| Ok(()))
        .unwrap();
    let mut worst = Duration::ZERO;
    for size in [1, 4] {
        for delay in [0, 5, 20, 60, 120, 200, 300, 400] {
            let run = InferenceRun::new().unwrap();
            let (result, requested) = std::thread::scope(|scope| {
                let stop = scope.spawn(|| {
                    std::thread::sleep(Duration::from_millis(delay));
                    let now = Instant::now();
                    run.terminate().unwrap();
                    now
                });
                let result =
                    session.prepared_batch_with_run(&images[..size], Some(&run), |_| Ok(()));
                let returned = Instant::now();
                (
                    result.map(|_| returned).map_err(|e| (e, returned)),
                    stop.join().unwrap(),
                )
            });
            let (label, returned) = match result {
                Ok(at) => ("finished first", at),
                Err((_, at)) => ("stopped", at),
            };
            let latency = returned.saturating_duration_since(requested);
            println!("STOP batch {size} after {delay} ms: {label} in {latency:?}");
            worst = worst.max(latency);
        }
    }
    // Report every sample before judging them.
    assert!(worst < Duration::from_millis(500), "{worst:?}");
    let after = session
        .prepared_batch_with_run(&images[..1], None, |_| Ok(()))
        .unwrap();
    assert!(difference(&after[0], &expected[0]) <= 1e-6);
}
