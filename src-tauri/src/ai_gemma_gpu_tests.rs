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
