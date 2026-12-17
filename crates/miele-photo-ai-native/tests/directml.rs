#![cfg(all(windows, feature = "diagnostics"))]
use miele_photo_ai_native::{Checkpoint, Session, SessionOptions};
use std::{path::PathBuf, time::Instant};

#[test]
#[ignore = "verified local bundle and DirectML hardware, synthetic inputs only"]
fn vision_provider_parity_and_fallback() {
    let root = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").unwrap());
    let env = ort::init()
        .with_name("Vision probe")
        .with_telemetry(false)
        .build()
        .unwrap();
    let opts = SessionOptions::new(true, 4)
        .unwrap()
        .with_balanced_cpu_scheduling()
        .with_unpadded_vision()
        .without_cpu_arena();
    let shapes = [
        (32, 32),
        (64, 8),
        (3, 4),
        (1, 72),
        (280, 1),
        (9, 16),
        (2, 3),
    ];
    let mut reference = Vec::<Vec<f32>>::new();
    let mut query = Vec::new();
    for adapter in [None, Some(0), Some(i32::MAX)] {
        let options = adapter.map_or(opts, |i| opts.with_directml_vision_probe(i));
        let mut session = if adapter == Some(0) {
            let target = PathBuf::from(std::env::var_os("OPENPHOTO_VISION_TRACE").unwrap());
            Session::load_profiled(&root, options, || Ok(env.clone()), &target)
        } else {
            Session::load(&root, options, || Ok(env.clone()))
        }
        .unwrap();
        assert_eq!(session.has_directml_vision(), adapter == Some(0));
        let actual = session.query("a colorful landscape").unwrap();
        if adapter.is_none() {
            query = actual;
        } else {
            assert_eq!(actual, query);
        }
        for (index, (w, h)) in shapes.into_iter().enumerate() {
            let rgb: Vec<_> = (0..w * h * 3)
                .map(|i| ((i * 71 + index as u32 * 3) % 256) as u8)
                .collect();
            let started = Instant::now();
            let result = session.image_rgb(w, h, &rgb).unwrap();
            assert_eq!(result.len(), 512);
            assert!(result.iter().all(|x| x.is_finite()));
            if adapter.is_none() {
                reference.push(result);
            } else {
                let delta = result
                    .iter()
                    .zip(&reference[index])
                    .map(|(x, y)| (x - y).abs())
                    .fold(0.0_f32, f32::max);
                println!(
                    "adapter {adapter:?} {w}x{h} {:?} delta {delta:e}",
                    started.elapsed()
                );
                assert!(delta <= 1e-5);
            }
            if adapter == Some(i32::MAX) {
                break;
            }
        }
        if adapter == Some(0) {
            let paths = session.finish_profiles().unwrap();
            let count = |i: usize| {
                let events: serde_json::Value =
                    serde_json::from_slice(&std::fs::read(&paths[i]).unwrap()).unwrap();
                events
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|e| {
                        e["cat"] == "Node" && e["args"]["provider"] == "DmlExecutionProvider"
                    })
                    .count()
            };
            assert_eq!(count(0), 0);
            let kernels = count(1);
            println!("DirectML vision kernels {kernels}");
            assert!(kernels > 0);
        }
    }
    let mut attempts = 0;
    let cancelled = Session::load_checked(
        &root,
        opts.with_directml_vision_probe(i32::MAX),
        || Ok(env.clone()),
        |point| {
            if point == Checkpoint::LoadVision {
                attempts += 1;
                if attempts == 2 {
                    return Err("cancel before CPU retry".into());
                }
            }
            Ok(())
        },
    );
    assert!(matches!(cancelled,Err(e) if e=="cancel before CPU retry"));
}
