//! Explicit GPU checks for the app session. Generated pictures and the pinned bundle only.
use super::*;
use std::time::{Duration, Instant};

fn photo(width: u32, height: u32) -> image::DynamicImage {
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([
            (x * 7 % 256) as u8,
            (y * 5 % 256) as u8,
            ((x ^ y) % 256) as u8,
        ])
    }))
}
fn difference(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!((a.len(), b.len()), (512, 512));
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0, f32::max)
}
/// Dedicated GPU memory of this process, from the Windows counters.
fn dedicated_mib() -> u64 {
    let script = format!(
        "$v=(Get-Counter '\\GPU Process Memory(pid_{}_*)\\Dedicated Usage' -ErrorAction SilentlyContinue).CounterSamples; [int64](($v | Measure-Object CookedValue -Sum).Sum / 1MB)",
        std::process::id()
    );
    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .unwrap()
}

#[test]
#[ignore = "verified local bundle and a DirectML adapter, generated pictures only"]
fn app_session_uses_gpu_then_moves_to_cpu_once_and_releases_memory() {
    let root = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").expect("bundle"));
    let mut cpu = GemmaSession::new(&root, Some("cpu")).unwrap();
    assert!(cpu.gpu_bundle.is_none(), "CPU only must never use the GPU");
    let reference = cpu.image(photo(320, 200)).unwrap();
    // Stop in the middle of the long CPU vision stage.
    let mut worst = Duration::ZERO;
    let mut stop = |session: &mut GemmaSession, after: u64, label: &str| {
        let begin = Instant::now();
        let limit = Duration::from_millis(after);
        let cancelled = || begin.elapsed() >= limit;
        let result = session.image_until(photo(320, 200), &cancelled, |_| {
            if cancelled() {
                Err("stopped".into())
            } else {
                Ok(())
            }
        });
        let wait = begin.elapsed().saturating_sub(limit);
        println!(
            "stop {label} after {after} ms: {result} in {wait:?}",
            result = if result.is_err() {
                "stopped"
            } else {
                "finished"
            }
        );
        assert!(wait < Duration::from_millis(500), "{label} {wait:?}");
        worst = worst.max(wait);
    };
    for after in [100, 1500, 6000] {
        stop(&mut cpu, after, "cpu");
    }
    assert_eq!(cpu.image(photo(320, 200)).unwrap(), reference);
    drop(cpu);

    let before = dedicated_mib();
    let mut session = GemmaSession::new(&root, Some("auto")).unwrap();
    assert!(session.gpu_bundle.is_some() && gpu::fallback().is_none());
    assert_eq!(session.model_key(), key());
    assert!(difference(&session.image(photo(320, 200)).unwrap(), &reference) <= 1e-5);
    let begin = Instant::now();
    for _ in 0..5 {
        session.image(photo(320, 200)).unwrap();
    }
    println!("gpu steady {:?} per photo", begin.elapsed() / 5);
    for after in [30, 120, 250] {
        stop(&mut session, after, "gpu");
    }
    // Stopping is not a GPU failure.
    assert!(session.gpu_bundle.is_some() && gpu::fallback().is_none());
    assert!(difference(&session.image(photo(320, 200)).unwrap(), &reference) <= 1e-5);
    let loaded = dedicated_mib();
    let release = Instant::now();
    drop(session);
    let release = release.elapsed();
    let after = dedicated_mib();
    println!("dedicated MiB before {before}, loaded {loaded}, after drop {after} in {release:?}; worst stop {worst:?}");
    assert!(loaded > before + 300 && after < before + 200);

    // A simulated device failure: cancellation wins, otherwise one CPU rebuild.
    let mut session = GemmaSession::new(&root, Some("auto")).unwrap();
    let error = session
        .move_to_cpu("device removed".into(), |_| Err("stopped".into()))
        .unwrap_err();
    assert_eq!(error, "stopped");
    assert!(session.gpu_bundle.is_some() && gpu::fallback().is_none());
    session
        .move_to_cpu("device removed".into(), |_| Ok(()))
        .unwrap();
    assert!(session.gpu_bundle.is_none());
    assert_eq!(gpu::fallback().as_deref(), Some("device removed"));
    assert_eq!(session.image(photo(320, 200)).unwrap(), reference);
    assert_eq!(
        session.move_to_cpu("again".into(), |_| Ok(())).unwrap_err(),
        "again"
    );
    // The next session respects the pause and stays on CPU.
    let next = GemmaSession::new(&root, Some("auto")).unwrap();
    assert!(next.gpu_bundle.is_none());
    gpu::working();
}

/// CPU and wall time of the last stretch. Cycle counts, because the ordinary
/// Windows CPU clock only moves in steps of 15.6 ms.
struct Meter {
    at: Instant,
    process: u64,
    thread: u64,
}
#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> *mut std::ffi::c_void;
    fn GetCurrentThread() -> *mut std::ffi::c_void;
    fn QueryProcessCycleTime(process: *mut std::ffi::c_void, cycles: *mut u64) -> i32;
    fn QueryThreadCycleTime(thread: *mut std::ffi::c_void, cycles: *mut u64) -> i32;
    fn GetProcessTimes(
        process: *mut std::ffi::c_void,
        created: *mut u64,
        ended: *mut u64,
        kernel: *mut u64,
        user: *mut u64,
    ) -> i32;
}
impl Meter {
    fn now() -> Self {
        let (mut process, mut thread) = (0, 0);
        // SAFETY: Pseudo handles of this process and thread, and live outputs.
        unsafe {
            assert_ne!(QueryProcessCycleTime(GetCurrentProcess(), &mut process), 0);
            assert_ne!(QueryThreadCycleTime(GetCurrentThread(), &mut thread), 0);
        }
        Self {
            at: Instant::now(),
            process,
            thread,
        }
    }
    /// Wall seconds, then process and calling thread cycles.
    fn since(&self, earlier: &Self) -> [f64; 3] {
        [
            (self.at - earlier.at).as_secs_f64(),
            (self.process - earlier.process) as f64,
            (self.thread - earlier.thread) as f64,
        ]
    }
    fn cpu_seconds() -> f64 {
        let (mut created, mut ended, mut kernel, mut user) = (0, 0, 0, 0);
        // SAFETY: FILETIME is two 32-bit halves of one 64-bit count of 100 ns.
        let ok = unsafe {
            GetProcessTimes(
                GetCurrentProcess(),
                &mut created,
                &mut ended,
                &mut kernel,
                &mut user,
            )
        };
        assert_ne!(ok, 0);
        (kernel + user) as f64 / 1e7
    }
}

/// What a photo costs, by stage. Each generated 12 MP JPEG is new to the session.
/// The first of a pair also brings a new input shape, which DirectML has to
/// prepare for. The second has other content in the same shape.
#[test]
#[ignore = "verified local bundle and a DirectML adapter, timing on a quiet PC"]
fn unseen_photo_cost_by_stage() {
    const PHASES: [&str; 4] = ["decode", "prepare", "vision", "text"];
    // Neighbors have different token counts, so each pair changes both inputs.
    const SHAPES: [(u32, u32); 10] = [
        (4000, 3000),
        (4619, 2598),
        (3464, 3464),
        (4243, 2828),
        (3873, 3098),
        (5477, 2191),
        (4899, 2449),
        (3742, 3207),
        (6000, 2000),
        (4427, 2711),
    ];
    let root = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").expect("bundle"));
    let folder = std::env::temp_dir().join(format!("openphoto-gpu-cost-{}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    let mut files = Vec::new();
    let mut bytes = 0;
    let mut previous = 0;
    for (index, (w, h)) in SHAPES.into_iter().enumerate() {
        let tokens = {
            let rgb = vec![0; (w * h * 3) as usize];
            miele_photo_ai_core::prepare_rgb(w, h, &rgb)
                .unwrap()
                .soft_tokens
        };
        assert_ne!(tokens, previous);
        previous = tokens;
        for copy in 0..2u32 {
            let seed = index as u32 * 2 + copy;
            let image = image::RgbImage::from_fn(w, h, |x, y| {
                let block = ((x * 12 / w + y * 9 / h + seed) % 5) * 40;
                let grain = (x.wrapping_mul(7919) ^ y.wrapping_mul(104_729)) >> 3 & 15;
                image::Rgb([
                    (x * 200 / w + block + seed * 29 + grain) as u8,
                    (y * 200 / h + block / 2 + seed * 53 + grain) as u8,
                    ((x ^ y) + seed * 11) as u8,
                ])
            });
            let mut jpeg = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 88)
                .encode_image(&image)
                .unwrap();
            bytes += jpeg.len();
            assert!(bytes < 400 << 20, "generated photos are too large");
            let path = folder.join(format!("{seed}.jpg"));
            std::fs::write(&path, &jpeg).unwrap();
            files.push((path, tokens, copy == 0));
        }
    }
    let mut session = GemmaSession::new(&root, Some("auto")).unwrap();
    assert!(session.gpu_bundle.is_some());
    session.image(photo(64, 64)).unwrap();
    let (begin, cpu) = (Meter::now(), Meter::cpu_seconds());
    let mut rows = Vec::new();
    for round in 0..2 {
        for (path, tokens, new_shape) in &files {
            let marks = std::cell::RefCell::new(vec![Meter::now()]);
            let decoded = crate::image_decode::decode(path).unwrap();
            marks.borrow_mut().push(Meter::now());
            session
                .image_until(decoded, &|| false, |point| {
                    if matches!(
                        point,
                        Checkpoint::Vision | Checkpoint::ImageText | Checkpoint::ImageFinished
                    ) {
                        marks.borrow_mut().push(Meter::now());
                    }
                    Ok(())
                })
                .unwrap();
            let marks = marks.into_inner();
            assert_eq!(marks.len(), PHASES.len() + 1);
            let phases: Vec<_> = marks.windows(2).map(|w| w[1].since(&w[0])).collect();
            rows.push((round, *tokens, *new_shape, phases));
        }
    }
    let cycles = Meter::now().since(&begin)[1];
    let rate = cycles / (Meter::cpu_seconds() - cpu);
    std::fs::remove_dir_all(&folder).unwrap();
    println!(
        "cycles per CPU second {rate:.4e}, {} MiB of photos",
        bytes >> 20
    );
    let ms = |v: f64| (v * 10_000.0).round() / 10.0;
    for (round, tokens, new_shape, phases) in &rows {
        let phases: Vec<_> = phases
            .iter()
            .map(|p| [ms(p[0]), ms(p[1] / rate), ms(p[2] / rate)])
            .collect();
        println!("PHOTO round {round} tokens {tokens} new {new_shape} wall/cpu/main {phases:?}");
    }
    for new_shape in [true, false] {
        let mut total = Vec::new();
        for phase in 0..=PHASES.len() {
            let mut stats = Vec::new();
            for column in 0..3 {
                let mut values: Vec<f64> = rows
                    .iter()
                    .filter(|row| row.2 == new_shape)
                    .map(|row| {
                        let sum = |range: &[[f64; 3]]| range.iter().map(|p| p[column]).sum();
                        let value: f64 = match phase {
                            4 => sum(&row.3),
                            _ => sum(&row.3[phase..=phase]),
                        };
                        ms(if column == 0 { value } else { value / rate })
                    })
                    .collect();
                values.sort_by(f64::total_cmp);
                stats.push((values[values.len() / 2], values[values.len() - 1]));
            }
            let name = PHASES.get(phase).copied().unwrap_or("photo");
            total.push(serde_json::json!({
                "phase": name, "wallMedianMs": stats[0].0, "wallMaxMs": stats[0].1,
                "cpuMedianMs": stats[1].0, "cpuMaxMs": stats[1].1, "mainThreadMedianMs": stats[2].0,
            }));
        }
        println!(
            "RESULT {}",
            serde_json::json!({ "newShape": new_shape, "photos": rows.len() / 2, "phases": total })
        );
    }
}
