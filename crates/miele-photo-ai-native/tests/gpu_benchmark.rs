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

// Neighbors have different token counts.
const OTHER_SHAPES: [(u32, u32); 6] = [
    (1600, 1200),
    (1920, 1080),
    (1200, 1200),
    (1800, 1200),
    (1500, 1200),
    (2000, 800),
];

/// Where Stop arrives, over the whole length of a photo and not only its start.
/// `OPENPHOTO_STOP_PLAN` lists groups such as `1:same:200,4:new:50`: photos per
/// batch, whether the shape repeats, and samples. Delays are spread evenly over
/// the last complete run under the same load. With `OPENPHOTO_STOP_TRACE`, a new
/// folder, the kernel trace shows which step each wait belongs to.
#[test]
#[ignore = "verified local bundle and DirectML hardware, minutes of GPU work"]
fn stop_latency_distribution() {
    const LIMIT: f64 = 500.0;
    let plan = std::env::var("OPENPHOTO_STOP_PLAN").expect("plan");
    let plan: Vec<(usize, bool, usize)> = plan
        .split(',')
        .map(|group| {
            let parts: Vec<_> = group.split(':').collect();
            assert!(matches!(parts[1], "same" | "new"), "{group}");
            (
                parts[0].parse().unwrap(),
                parts[1] == "new",
                parts[2].parse().unwrap(),
            )
        })
        .collect();
    let trace = std::env::var_os("OPENPHOTO_STOP_TRACE").map(PathBuf::from);
    let samples: usize = plan.iter().map(|group| group.2).sum();
    // A trace grows by about 1 MB per sample.
    assert!(samples <= if trace.is_some() { 150 } else { 5000 });
    let env = ort::init()
        .with_name("GPU stop latency")
        .with_telemetry(false)
        .build()
        .unwrap();
    let mut session = match &trace {
        Some(folder) => {
            Session::load_profiled(&bundle(), options("gpu-full"), || Ok(env), folder).unwrap()
        }
        None => Session::load(&bundle(), options("gpu-full"), || Ok(env)).unwrap(),
    };
    let status = session.gpu_status();
    assert!(status.vision && status.text, "{:?}", status.fallback);
    let largest = plan.iter().map(|group| group.0).max().unwrap() as u32;
    let photos: Vec<Vec<PreparedImage>> = OTHER_SHAPES
        .iter()
        .map(|&(w, h)| {
            (0..largest)
                .map(|seed| PreparedImage::new(w, h, photo(w, h, seed)).unwrap())
                .collect()
        })
        .collect();
    for pair in photos.windows(2) {
        assert_ne!(pair[0][0].patches(), pair[1][0].patches());
    }
    let expected = session
        .prepared_batch_with_run(&photos[0][..1], None, |_| Ok(()))
        .unwrap();
    let (mut call, mut shape, mut seed) = (1usize, 0usize, 0x9e37_79b9_u64);
    let mut worst = 0.0_f64;
    for (batch, new, samples) in plan {
        let group = format!("{batch} {}", if new { "new shape" } else { "same shape" });
        let (mut full, mut waits, mut fulls) = (Duration::ZERO, Vec::new(), Vec::new());
        for sample in 0..samples {
            // Time complete runs now and then, because the load changes.
            for again in [true, false] {
                if again && !sample.is_multiple_of(8) {
                    continue;
                }
                if new {
                    shape = (shape + 1) % photos.len();
                }
                let images = &photos[shape][..batch];
                let started = Instant::now();
                if again {
                    // A repeated shape needs one run before it counts as repeated.
                    if !new && sample == 0 {
                        session
                            .prepared_batch_with_run(images, None, |_| Ok(()))
                            .unwrap();
                        call += 1;
                    }
                    let started = Instant::now();
                    session
                        .prepared_batch_with_run(images, None, |_| Ok(()))
                        .unwrap();
                    call += 1;
                    full = started.elapsed();
                    fulls.push(ms(full));
                    continue;
                }
                seed = seed
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                let delay = full.mul_f64((seed >> 33) as f64 / (1u64 << 31) as f64);
                let run = InferenceRun::new().unwrap();
                let marks = std::cell::RefCell::new(Vec::new());
                let (result, returned, requested) = std::thread::scope(|scope| {
                    let stop = scope.spawn(|| {
                        std::thread::sleep(delay.saturating_sub(started.elapsed()));
                        let now = Instant::now();
                        run.terminate().unwrap();
                        now
                    });
                    let result = session.prepared_batch_with_run(images, Some(&run), |point| {
                        marks.borrow_mut().push((point, Instant::now()));
                        Ok(())
                    });
                    let returned = Instant::now();
                    (result, returned, stop.join().unwrap())
                });
                call += 1;
                if requested >= returned {
                    continue; // Nothing was running any more.
                }
                if let Err(error) = &result {
                    assert!(error.to_lowercase().contains("terminat"), "{error}");
                }
                let wait = ms(returned - requested);
                let marks = marks.into_inner();
                let stage = marks.iter().rev().find(|mark| mark.1 <= requested);
                println!(
                    "STOP {}",
                    serde_json::json!({
                        "group": group, "call": call - 1, "waitMs": wait,
                        "afterMs": ms(requested - started), "fullMs": ms(full),
                        "stage": stage.map(|mark| format!("{:?}", mark.0)),
                        "reached": format!("{:?}", marks.last().unwrap().0),
                        "stopped": result.is_err(),
                    })
                );
                waits.push(wait);
            }
        }
        waits.sort_by(f64::total_cmp);
        fulls.sort_by(f64::total_cmp);
        let at = |part: f64| waits[((waits.len() - 1) as f64 * part).round() as usize];
        println!(
            "RESULT {}",
            serde_json::json!({
                "group": group, "samples": waits.len(), "medianMs": at(0.5), "p90Ms": at(0.9),
                "p99Ms": at(0.99), "maxMs": at(1.0),
                "overLimit": waits.iter().filter(|wait| **wait >= LIMIT).count(),
                "fullRunMedianMs": fulls[fulls.len() / 2], "fullRunMaxMs": fulls.last(),
            })
        );
        worst = worst.max(at(1.0));
    }
    let after = session
        .prepared_batch_with_run(&photos[0][..1], None, |_| Ok(()))
        .unwrap();
    assert!(difference(&after[0], &expected[0]) <= 1e-6);
    if trace.is_some() {
        session.finish_profiles().unwrap();
    }
    // Report every sample before judging them.
    assert!(worst < LIMIT, "{worst} ms");
}

/// DirectML keeps what it prepared for the first shape only. A session that
/// starts with a rare shape must still recognize ordinary photos quickly.
#[test]
#[ignore = "verified local bundle and DirectML hardware"]
fn rare_first_shape_does_not_slow_down_later_photos() {
    let env = ort::init()
        .with_name("First shape")
        .with_telemetry(false)
        .build()
        .unwrap();
    // 16:10 has 273 tokens. The others have 256, 260 and 252.
    let shapes = [(1600, 1000), (1200, 1200), (1800, 1200), (1500, 1200)];
    let photos: Vec<_> = (0..4)
        .map(|i| photo(shapes[i].0, shapes[i].1, i as u32))
        .collect();
    let mut results = Vec::new();
    for mode in ["cpu4", "gpu-full"] {
        let mut session = Session::load(&bundle(), options(mode), || Ok(env.clone())).unwrap();
        for order in [[0, 1, 2, 3], [0, 3, 2, 1]] {
            for i in order {
                let (w, h) = shapes[i];
                let started = Instant::now();
                let vector = session.image_rgb(w, h, &photos[i]).unwrap();
                results.push((mode, i, started.elapsed(), vector));
            }
        }
    }
    let (cpu, gpu) = results.split_at(8);
    for (a, b) in cpu.iter().zip(gpu) {
        let delta = difference(&a.3, &b.3);
        println!("PHOTO {:?} {:?} difference {delta:e}", shapes[b.1], b.2);
        assert!(delta <= 1e-5);
    }
    // The first photo includes the setup, so compare with the second rare one.
    let rare = gpu[4].2;
    let slowest = gpu.iter().filter(|r| r.1 != 0).map(|r| r.2).max().unwrap();
    assert!(slowest < rare.mul_f64(0.8), "{slowest:?} against {rare:?}");
}

/// A generated load for the measurements above, in its own process. It ends when
/// the script closes its input, when the script dies, or after its time limit.
#[test]
#[ignore = "competing load, started by measure-gpu-recognition.ps1"]
fn competing_load() {
    use std::sync::atomic::{AtomicBool, Ordering};
    static ENDED: AtomicBool = AtomicBool::new(false);
    let kind = std::env::var("OPENPHOTO_LOAD").expect("cpu or gpu");
    let seconds: u64 = std::env::var("OPENPHOTO_LOAD_SECONDS").map_or(300, |v| v.parse().unwrap());
    assert!(seconds <= 1800);
    let limit = Instant::now() + Duration::from_secs(seconds);
    std::thread::spawn(|| {
        let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
        ENDED.store(true, Ordering::Relaxed);
    });
    let running = || !ENDED.load(Ordering::Relaxed) && Instant::now() < limit;
    if kind == "cpu" {
        let threads = std::thread::available_parallelism().unwrap().get();
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| {
                    let mut value = 1u64;
                    while running() {
                        for _ in 0..100_000 {
                            value = std::hint::black_box(value.wrapping_mul(31).rotate_left(7));
                        }
                    }
                });
            }
            println!("LOAD ready");
        });
        return;
    }
    let batch: u32 = std::env::var("OPENPHOTO_BENCH_BATCH").map_or(1, |v| v.parse().unwrap());
    let env = ort::init()
        .with_name("Competing load")
        .with_telemetry(false)
        .build()
        .unwrap();
    let mut session = Session::load(&bundle(), options("gpu-full"), || Ok(env)).unwrap();
    assert!(session.gpu_status().vision && session.gpu_status().text);
    let images: Vec<_> = (0..batch)
        .map(|seed| PreparedImage::new(4000, 3000, photo(4000, 3000, seed)).unwrap())
        .collect();
    let mut rounds = 0;
    while running() {
        session
            .prepared_batch_with_run(&images, None, |_| Ok(()))
            .unwrap();
        rounds += 1;
        if rounds == 1 {
            println!("LOAD ready");
        }
    }
    println!("LOAD ended after {rounds} rounds");
}
